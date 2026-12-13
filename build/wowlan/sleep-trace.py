#!/usr/bin/env python3
"""Say where the last sleep stopped (kernel 11 and later, patch 0039). Runs on the Surface, no root.

The kernel keeps the progress of each sleep in the PMIC's backup registers, which survive holding the power
button, and logs what it finds there at the next boot. This reads that line and looks up the device hash.
Usage: sleep-trace.py [boot]     boot as for journalctl -b: 0 = this one (default), -1 = the one before
"""
import os
import re
import subprocess
import sys


def name_hash(name):
    """FNV-1a folded to 16 bits, as name_hash() in drivers/mfd/tps65910-sleep-trace.c"""
    h = 0x811C9DC5
    for byte in name.encode():
        h = (h ^ byte) * 0x01000193 & 0xFFFFFFFF
    return (h ^ h >> 16) & 0xFFFF


def devices():
    names = set()
    for path, dirs, files in os.walk("/sys/devices"):
        if "uevent" in files:
            names.add(os.path.basename(path))
    return names


boot = sys.argv[1] if len(sys.argv) > 1 else "0"
log = subprocess.run(["journalctl", "-k", "-b", boot, "-o", "short-precise", "--no-pager"],
                     check=False, capture_output=True, text=True).stdout
lines = [line for line in log.splitlines() if "sleep trace:" in line]
if not lines:
    sys.exit("no 'sleep trace' lines in this boot's kernel log (older kernel?)")
print("\n".join(lines))

for line in lines:
    found = re.search(r"DID NOT FINISH: stage (\d+), (.*), device hash ([0-9a-f]{4})", line)
    if not found:
        continue
    stage, text, value = found.groups()
    if value == "0000":
        print(f"-> stopped in stage {stage} ({text}), between devices")
        continue
    names = sorted(n for n in devices() if name_hash(n) == int(value, 16))
    print(f"-> stopped in stage {stage} ({text}) at device: {' or '.join(names) or 'unknown, hash ' + value}")
