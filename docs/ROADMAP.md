# Roadmap

Roughly in order of impact. Contributions and test reports are welcome, especially from other devices
(different microSD cards, Touch Cover, HDMI monitors).

## 1. Untethered boot (EFI)

This is the biggest gap: today every cold boot needs the PC. The software route is EFI boot (Yahallo
jailbreak, Windows Boot Manager, then GRUB or the EFI stub).

1. Build an EFI-bootable image.
2. Confirm L2, DVFS and Wi-Fi under EFI.
3. Port this project's APX DTS changes (0031, 0033, Bluetooth, HDMI) to `tegra30-microsoft-surface-rt-efi.dts`.
4. Find out why 2 GiB breaks under EFI (EFI memory map / reserved regions).
5. Get cpuidle LP2: it needs the TrustZone SMC that Windows uses for CPU power-down. The TrustZone code has
   to be reverse-engineered; the wiki gives MVBAR as 0x811f8000.

## 2. Hardware still open

- Audio: listen test (speakers, headphones, switching with the UCM profile), and the intermittent
  `wm8962 ... ASoC error (-16)` at boot.
- Microphone: levels of the internal one, and the headset microphone on IN3R (patches 0043/0044).
- HDMI: hotplug, modes, a second output in rtshell, HDMI audio.
- Wake over Wi-Fi: overnight drain (see [HARDWARE.md](HARDWARE.md#wake-over-wi-fi)). The power I2C bus wakes ~92 times/s at idle; the source is unknown.
- Bluetooth sleep-configuration vendor commands (see [BLUETOOTH.md](BLUETOOTH.md)).
- Front camera (series exists upstream; needs a debayer path), H.264 decode in a video player.
- Text console (fbcon) ghosting.

## 3. GPU

- Cheaper `fwidth`: one `fwidth` in a small shader takes about half of the 63 EXEC slots (`docs/GPU.md`).

## 4. rtshell

- A third style with floating windows, next to the Start screen and the iPad-like one.
- Rotation while a video is on the overlay plane.

## 5. Upstreaming

- 0034 (sdhci-tegra UHS switch check) probably affects every Tegra SDHCI board that tries UHS. It is a
  candidate for mainline.
- 0040 (gpio-tegra: an active level wake interrupt is unmasked on resume) and 0035 (ARM hw_breakpoint) are not specific
  to this device either.
- The grate Mesa work, the KWin graceful-degradation changes and the kernel grate fixes (0030, 0032, 0036) could go
  to libre-tegra / KDE. The underlay order fix could go to Smithay.
