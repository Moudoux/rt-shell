#!/bin/sh
# Root, on the Surface. Raises mwifiex's debug mask for SECS seconds (default 150, two
# of rtshell's 61 s dark-wait sleeps), so the kernel log shows what the card sent on
# the SDIO interrupt that ends a sleep: interrupt status (INTR), event cause (EVENT),
# received packets (DATA, lengths and ports only), commands (CMD, ids only).
# 0x7f = MSG|FATAL|ERROR|DATA|CMD|EVENT|INTR. Never the *_D dump levels: they print
# frame and key contents. The console is silenced meanwhile (each message costs ~8 ms
# on the serial console), and both are restored at the end.
# Log: journalctl -k --since "<start time printed below>"
set -u
secs=${1:-150}
mask=/sys/kernel/debug/mwifiex/mlan0/debug_mask
[ -w "$mask" ] || {
	echo "no $mask (run as root)"
	exit 1
}

old_mask=$(sed -n "s/.*=//p" "$mask")
old_printk=$(cut -f1 /proc/sys/kernel/printk)
restore() {
	echo "$old_mask" >"$mask"
	echo "$old_printk" >/proc/sys/kernel/printk
	echo "restored: debug_mask $(cat "$mask"), console loglevel $(cut -f1 /proc/sys/kernel/printk)"
}
trap restore EXIT HUP INT TERM

echo "start $(date '+%F %T'), mask was $old_mask, console loglevel was $old_printk"
echo 4 >/proc/sys/kernel/printk
echo 0x7f >"$mask"
echo "debug_mask now $(cat "$mask"); waiting $secs s (rtshell keeps suspending on its own)"
sleep "$secs"
echo "end $(date '+%F %T')"
