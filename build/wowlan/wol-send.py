#!/usr/bin/env python3
"""Broadcast magic packets: wol-send.py MAC BROADCAST_ADDRESS [SECONDS [INTERVAL]]"""
import socket
import sys
import time

mac = bytes.fromhex(sys.argv[1].replace(":", ""))
assert len(mac) == 6
seconds = float(sys.argv[3]) if len(sys.argv) > 3 else 0
interval = float(sys.argv[4]) if len(sys.argv) > 4 else 1
s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
s.setsockopt(socket.SOL_SOCKET, socket.SO_BROADCAST, 1)
end = time.monotonic() + seconds
sent = 0
while True:
    s.sendto(b"\xff" * 6 + mac * 16, (sys.argv[2], 9))
    sent += 1
    if time.monotonic() + interval > end:
        break
    time.sleep(interval)
print(f"{time.strftime('%H:%M:%S')} sent {sent}")
