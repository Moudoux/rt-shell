#!/bin/sh
# Root, on the Surface. Puts mwifiex's stored host sleep conditions back to 0 (wake
# only on the WoWLAN filter) after the cancel race left them at 0xffffffff/0xfffffffd
# (wake on any broadcast, multicast and MAC event). Kernels up to 13; 14 fixes the race.
# The write also activates host sleep while awake (debugfs.c mwifiex_hscfg_write);
# the next packet sent cancels it, as in pu5-probe.py. Not cancelled here with -1:
# a second cancel in flight is what causes the race.
set -u
f=/sys/kernel/debug/mwifiex/mlan0/hscfg
[ -w "$f" ] || {
	echo "no $f (run as root)"
	exit 1
}
echo "before: $(cat "$f")   (conditions gpio gap; 4294967293 = 0xfffffffd = the fault)"
echo "0 0xff 0xff" >"$f"
sleep 2
echo "after:  $(cat "$f")   (want: 0 0xff 0xff)"
