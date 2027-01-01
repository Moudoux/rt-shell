#!/bin/sh
# Rejoins the Wi-Fi N times and records the order in which mwifiex hands the
# handshake frames and the key command (0x5e) to the chip. Run as root on the
# Surface: sh rejoin-trace.sh CONNECTION [ROUNDS]   (CONNECTION: its NetworkManager name)
# Looks for the cause of "reason 15" (4-way handshake timeout) after a join.
#
# Debug mask 0x1f = MSG|FATAL|ERROR|DATA|CMD: names and ports only. Never set
# 0x10000/0x20000 (DAT_D/CMD_D) here: they dump buffers, with the keys in them.
#
# The console is silenced meanwhile: with the serial console each message takes
# ~8 ms, which delays the key enough to hide a race (30 of 30 joins fine).
set -u

con=${1:?usage: rejoin-trace.sh CONNECTION [ROUNDS]}
rounds=${2:-40}
mask=/sys/kernel/debug/mwifiex/mlan0/debug_mask
dir=$(dirname "$(readlink -f "$0")")
out=$dir/rejoin-trace.log

[ "$(id -u)" = 0 ] || {
	echo "run this as root" >&2
	exit 1
}
[ -w "$mask" ] || {
	echo "no $mask" >&2
	exit 1
}
old=$(sed 's/.*=//' "$mask")
level=$(cut -f1 /proc/sys/kernel/printk)
restore() { echo "$old" >"$mask"; }
# Not dmesg -n: it refuses levels above 8, and the Surface runs at 15.
trap 'restore; echo "$level" >/proc/sys/kernel/printk' EXIT
trap 'exit 1' INT TERM HUP

echo 1 >/proc/sys/kernel/printk
start=$(date '+%Y-%m-%d %H:%M:%S')
i=1
while [ "$i" -le "$rounds" ]; do
	echo "rejoin-trace: round $i" >/dev/kmsg
	echo 0x1f >"$mask"
	nmcli connection up "$con" >/dev/null 2>&1
	# The access point gives up 3.1 s after a bad handshake.
	sleep 5
	restore
	echo "rejoin-trace: end $i" >/dev/kmsg
	sleep 4
	echo "round $i of $rounds"
	i=$((i + 1))
done

journalctl -k --no-pager -o short-precise --since "$start" |
	grep -E 'rejoin-trace|send EAPOL|DNLD_CMD|CMD_RESP|port=.*mp_wr_bitmap|assoc|reason code' >"$out"
chmod 644 "$out"
echo "failed joins: $(grep -c 'reason code 15' "$out") of $rounds; log: $out"
