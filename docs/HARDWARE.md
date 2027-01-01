# Hardware status

Status with this repository's kernel (`linux-surface-rt` 7.0.1, build 12), booted via APX, checked on one
Surface RT 32 GB in November and December 2026.

| Component | State | Notes |
|---|---|---|
| Display, backlight | Works | 8 bits per colour since patch 0036 (the display controller sent 6). rtshell sets a 60.00 Hz mode; the panel's preferred mode really runs at 61.83 Hz. |
| Touchscreen | Works | Multi-touch, edge gestures and the on-screen keyboard in rtshell. |
| Type Cover | Works, hotplug too | surface-rt-patches 0002 keeps `vdd_cover` on. The Touch Cover (capacitive) is untested. |
| Buttons (power, volume, Windows) | Work | The Windows button goes Home; the power button sleeps. |
| Lid (hall sensor) | Works | Closing suspends, opening wakes. |
| Auto-rotation / tablet mode | Works | rtshell rotates to all four orientations, touch follows. |
| Battery / charger | Readings work | Shown on Home and in the Control Center. Asleep ~2.2 %/h (~0.5 W, about 1.8 days from full; measured with wake over Wi-Fi off); awake with the screen off ~8 %/h (~1.8 W). |
| CPU DVFS, cpuidle, thermal | Work | 51 MHz-1.4 GHz, 3 idle states. `build/perf/surface-rt-cpufreq.conf` tunes ondemand for the desktop. |
| Suspend / resume | Works (deep = LP2) | Wake by power button, lid or [Wi-Fi](#wake-over-wi-fi). Wi-Fi, GPU, touch, Bluetooth and the lock screen survive. LP1/LP0 are not done. |
| GPU (GR3D/GR2D) | Works | See [GPU.md](GPU.md). |
| Wi-Fi (Marvell 88W8797, SDIO) | Works, **WPA2 only** | surface-rt-patches 0025 powers the chip under APX. The firmware has no WPA3-SAE (hardware/firmware limit). |
| Bluetooth (88W8797, UART) | Works | Needs firmware extracted from Windows: [BLUETOOTH.md](BLUETOOTH.md). No wake from suspend. |
| microSD | Works, UHS-I SDR104 (~84 MB/s) | Patch 0034: sdhci-tegra stops clocking the card between commands, so mainline's post-CMD11 DAT0 check never saw the card release DAT. Before the patch, cards fell back to 25 MB/s high speed. |
| USB-A host | Works | |
| Sensors (accel, gyro, magnetometer, light) | Enumerate over IIO | The accelerometer drives auto-rotation. The light sensor read 0 lux in one test. |
| Speakers / headphones (WM8962) | Devices present | surface-rt-tools installs an ALSA UCM profile with separate speaker and headphone devices. Listen test not done yet on the author's tablet. An intermittent `wm8962 ... ASoC error (-16)` at boot (2 of 6 boots); the card still registers. |
| Microphone | Works for the reporter of [issue #1](https://github.com/Moudoux/rt-shell/issues/1) | Needs kernel build 15 (patches 0043 and 0044). The digital microphone is on the codec's GPIO2 (clock) and GPIO5 (data), and Tegra GPIO S3 powers it while recording. Before, its clock was on GPIO3, the codec's interrupt output: an interrupt storm that ended in "irq: nobody cared". The headset microphone (IN3R) has a route but is untested. Not yet tried on the author's tablet. |
| HDMI | **Untested** | surface-rt-patches 0029 is applied. Upstream reports 1920x1080@60 working. |
| Front camera | Not in this kernel | surface-rt-patches' camera series captures raw Bayer; a userspace debayer path is needed. |
| Rear camera | Not working | Never answered in upstream tests. |
| H.264 decode (tegra_vde) | Works | Used by [annex](https://github.com/Moudoux/annex) and GStreamer's `v4l2slh264dec`. The GPU can't sample its YU12 frames, so rtshell shows them on an overlay plane under the UI. |
| eMMC (Windows), SPI flash | Never written | Keep it that way. |

## Wake over Wi-Fi

Since kernel build 12 a sleeping Surface can be woken with a magic packet. It is off by default.

```sh
nmcli connection modify <your Wi-Fi> 802-11-wireless.wake-on-wlan magic && nmcli connection up <your Wi-Fi>   # tablet
build/wowlan/wol-send.py <Surface's Wi-Fi MAC> <Surface's IP>                                                # PC
```

- **Send it to the Surface's own address.** Broadcast packets didn't wake it in testing.
- The PC must still know the Surface's MAC, and a sleeping Surface doesn't answer ARP. Turn on proxy ARP on the access
  point, or add a permanent neighbour entry on the PC.
- The Surface answers pings about 5 s after the packet. Sleeps of up to 46 h held. The battery drain with it on is
  not measured.
- **Use kernel build 14 or newer.** Before it, two overlapping cancels after a wake could leave the chip set to wake on
  any broadcast, and nearly every later sleep ended within a second (patch 0042). `build/wowlan/hscfg-reset.sh` resets
  that on an older kernel without a reboot; `wake-trace.sh` logs what ended a sleep.
- Kernel build 13 fixed failed rejoins ("reason 15", a 4-way handshake timeout): the key could overtake the last
  handshake frame (patch 0041). Before: 19 of 157 joins failed; after: 0 of 40 (`build/wifi/rejoin-trace.sh`).
- An access point that changes channel also wakes the Surface. If [annex](https://github.com/Moudoux/annex) put it to
  sleep with the PC, rtshell then keeps the screen off and goes back to sleep once the Wi-Fi is back.
- The firmware never raises its wake GPIO, so the chip signals over the SDIO interrupt (patch 0039). It also needs the wake
  filter command the Windows driver uses (0038) and a fix for a hang in gpio-tegra's resume path (0040).
- The kernel records each sleep's progress in the PMIC. After a hang, `build/wowlan/sleep-trace.py` on the tablet says
  where it stopped.

## Hard limits

These can't be fixed in software:

- Wi-Fi is WPA2 only.
- The GPU is GLES 2.0 class with FP20 fragment precision and short shader programs.
- APX boot is tethered. The SPI flash is reportedly write-locked; this claim is unverified.

## Boot quirk

After any normal power-off (Linux or Windows), the bootrom does enter RCM: the screen is black and the PC
sees a USB device. But enumeration then fails (`device descriptor read/64, error -110/-71`). Holding Power
about 10 s first clears it. The cause is somewhere in the always-on power domain and hasn't been identified;
it may be inherent to the device. The Open Surface RT wiki gives the same advice.
