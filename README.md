<div align="center">

<img src="shell/assets/rtshell.svg" width="180" alt="rtshell: a scallop shell over the Home bar">

# rtshell

**A touch-first Linux desktop for the Microsoft Surface RT, with everything needed to run it.**

Full-screen apps, edge swipes and live tiles at 60 fps on a 2012 tablet, in about 210 MB of RAM.

![Arch Linux ARM](https://img.shields.io/badge/Arch_Linux-ARMv7-5b3df5?style=for-the-badge&logo=archlinux&logoColor=white)
![Wayland](https://img.shields.io/badge/Wayland-Smithay-8a3df2?style=for-the-badge&logo=wayland&logoColor=white)
![Rust](https://img.shields.io/badge/Rust-GLES_2.0-b03df0?style=for-the-badge&logo=rust&logoColor=white)
[![MIT licence](https://img.shields.io/badge/licence-MIT-ff5c9a?style=for-the-badge)](LICENSE)

[The shell](#the-shell) •
[What works](#what-works) •
[Getting started](#getting-started) •
[Known issues](#known-issues) •
[Install guide](docs/INSTALL.md)

</div>

![Start screen with a notification](docs/screenshots/rtshell-start.png)

---

rtshell is a Wayland compositor and shell in one Rust process, built on
[Smithay](https://github.com/Smithay/smithay) for one device: the first-generation Surface RT (NVIDIA Tegra 3, 2 GB
RAM, 1366x768). Mainstream desktops are too heavy for it, so rtshell draws everything itself with GLES 2.0 and stays
within what the GPU can fill.

A shell alone doesn't get a Surface RT to boot Linux, so this repository has the rest of the stack too:

| Layer | What |
|---|---|
| **Desktop** | rtshell: shell, lock screen, login screen, on-screen keyboard, Settings |
| **GPU** | Mesa's open-source grate driver, with fixes and draw batching from this project |
| **System** | Arch Linux ARM (armv7h) on a microSD card, with a local pacman repo for the patched packages |
| **Kernel** | libre-tegra 7.0.1 + [surface-rt-patches](https://github.com/ThatzOkay/surface-rt-patches) + this project's patches 0030-0044 |
| **Boot** | APX: Fusée Gelée over USB loads U-Boot into RAM. Windows on the eMMC and the SPI flash are never written. |

> **Hobby project, works on the author's device.** It is not a polished distribution: you build everything from source.
> Read [Known issues](#known-issues) first, above all that every cold boot needs a PC.

## The shell

| | |
|---|---|
| ![Settings: Personalize](docs/screenshots/rtshell-settings-personalize.png) | ![Settings: Keyboard](docs/screenshots/rtshell-settings-keyboard.png) |
| ![Settings: Power and sleep](docs/screenshots/rtshell-settings-power.png) | ![Settings: About](docs/screenshots/rtshell-settings-about.png) |

- **Home:** Start screen with live tiles, All apps and search. Apps run full screen, or two side by side in split view.
- **Edge swipes:** Home, Overview of running apps, previous app, close, and the Control Center (Wi-Fi, Bluetooth,
  brightness, volume, rotation, notifications).
- **Keyboards:** built-in on-screen keyboard; Type Cover shortcuts (Super for Home, Alt+Tab, Super+A, Super+I, ...).
- **Session:** lock screen and login screen (greetd) in the same style, idle dim/blank/sleep, power button = sleep.
  Login to Home takes about 2 s.
- **Settings app:** Wi-Fi, Bluetooth, light/dark, accent colour, wallpaper, keyboard layout, touch, power, default apps.
- **Themes:** every colour, size and motion value comes from a theme file that reloads live. The default look follows the
  Windows 8/RT layout, without Microsoft artwork or fonts. `style = "ipad"` switches to pages of app icons with a dock.
- **Apps:** Wayland and, through Xwayland, X11. Screenshots with Power + Volume down or Super+Shift+S.
- **Wireless monitor:** with [annex](https://github.com/Moudoux/annex) the Surface is a 60 Hz touch monitor for a PC.
  rtshell puts the decoded video straight on a display plane, can keep it in front when the session locks by itself, and the
  Surface can wake over Wi-Fi.

## What works

| Area | State |
|---|---|
| Display, touch, Type Cover, buttons, lid, rotation | Work. The panel runs at 60.00 Hz and 8 bits per colour. |
| GPU | GLES 2.0 through grate; shell animations at about 60 fps |
| Chromium | Renders on the GPU with the launcher in `build/chromium/` ([docs/GPU.md](docs/GPU.md#browsers)) |
| Wi-Fi | Works, **WPA2 only** (the firmware has no WPA3-SAE) |
| Bluetooth | Works with firmware you extract from your own Windows RT 8.1 driver ([docs/BLUETOOTH.md](docs/BLUETOOTH.md)) |
| Sleep | Works: about 2.2 % of the battery per hour. Wake by power button, lid or a Wi-Fi magic packet. |
| CPU scaling, idle states, thermal, battery, sensors | Work |
| microSD | UHS-I SDR104, ~84 MB/s |
| Audio | Devices present, volume control works; listen test not done. Microphone: works for one tester with kernel build 15. HDMI: untested. Cameras: not enabled. |

Full table: [docs/HARDWARE.md](docs/HARDWARE.md).

## Getting started

Follow [docs/INSTALL.md](docs/INSTALL.md). In short, on the PC:

```sh
./fetch-sources.sh                    # upstream trees at pinned commits + all patches -> sources/
docker build -t srt-cross build/docker
# kernel, U-Boot, Fusée payload, SD image, mesa-grate: one command each, see docs/INSTALL.md
build/shell/mksysroot.py              # armv7h sysroot from Arch Linux ARM packages (no emulation)
build/shell/build.sh shell --release  # cross-build rtshell
build/repo/make-repo.sh               # package it all into the local [surface] pacman repo
```

You need:

- a Surface RT (first generation), a USB A-to-A cable and a microSD card of 16 GB or more;
- an x86_64 Linux PC with Docker and qemu-user binfmt, preferably Arch Linux (the repo scripts use `makepkg`,
  `repo-add` and `vercmp`);
- about 40 GB of disk space.

To try rtshell without a Surface, run it nested in a window on your Linux desktop:

```sh
cd shell && cargo run --no-default-features --features winit -- --nested   # needs the patched sources/smithay
```

## Repository layout

```
shell/               rtshell (Rust, Smithay); themes and logo in shell/assets
fetch-sources.sh     clones every upstream tree at a pinned commit, applies the patches (sources/, not tracked)
build/
  shell/             rtshell cross build (sysroot, build, deploy), session script, greetd configs, Smithay patch
  docker/            srt-cross image: Debian cross toolchain (kernel, U-Boot, payloads, image assembly)
  fusee/             setup.sh (payload + pyusb), boot-apx.sh (tethered APX boot), udev rule
  u-boot/            mainline U-Boot surface-rt_defconfig
  kernel/            build.sh, config fragment, our kernel patches 0030-0044
  mesa/              mesa-grate PKGBUILD + our grate patch, built under qemu
  rootfs/            Arch Linux ARM SD image: customize.sh (in an armv7 container), overlay, assemble.sh
  repo/              local [surface] pacman repo: kernel, rtshell, annex and surface-rt-tools packages, safe updates
  bluetooth/         firmware install script, extractor patch (second accepted Windows driver build)
  chromium/          Chromium for armhf with GPU rendering on grate
  wowlan/            wake-on-WLAN helpers
  gltest/, perf/     GPU shader tests and performance tools used during driver work
  apps/              Firefox prefs for this hardware
  kde/               optional: KDE Plasma rebuilds for armv7h, the desktop before rtshell
docs/                install guide, hardware status, GPU notes, Bluetooth, Plasma, background research, roadmap
```

## Known issues

- **Tethered boot.** Every cold boot needs the PC, the cable and `build/fusee/boot-apx.sh`, and so does
  every reboot: a reset drops U-Boot from RAM, and the tablet starts Windows. Waking from sleep doesn't.
  Untethered EFI boot is the main open project ([docs/ROADMAP.md](docs/ROADMAP.md)).
- **After any normal power-off (Linux or Windows), APX mode doesn't enumerate on USB** until you hold Power for
  about 10 s. So: power off, hold Power ~10 s, then Volume Up + Power.
- Wi-Fi is WPA2 only (firmware limit).
- The GPU is GLES 2.0 class with FP20 fragment precision. Some shaders exceed the hardware limits and fall back or are
  skipped. Firefox renders in software (its GPU renderer needs GLES 3.0).
- Wake over Wi-Fi needs kernel build 14: with older builds, sleeps could start ending within a second after a wake.
- Microphone, HDMI, audio listen test and cameras: see [docs/HARDWARE.md](docs/HARDWARE.md).
- The text console (fbcon) shows ghosted glyphs. This is cosmetic.

## Credits

This builds directly on the work of others:

- [Smithay](https://github.com/Smithay/smithay), the Wayland compositor library rtshell is built on
- [ThatzOkay/surface-rt-patches](https://github.com/ThatzOkay/surface-rt-patches): Surface RT kernel patches
  (audio, cover, Wi-Fi, Bluetooth, HDMI), the Mesa grate series 0001-0019 and the Bluetooth firmware extractor;
  ThatzOkay also worked out how the GPU does stencil and derivatives, which our Mesa patch follows
- [libre-tegra](https://codeberg.org/libre-tegra) kernel and Mesa (grate driver), and the
  [grate-driver](https://github.com/grate-driver) project before it
- [Open Surface RT](https://github.com/Open-Surface-RT): fusee-tools, fusee-launcher, the wiki and the
  mainline U-Boot `surface-rt_defconfig` work
- [Surface-RT-Nura](https://github.com/DaFr0n/Surface-RT-Nura): the WM8962 clock fixes and the ALSA UCM profile (MIT)
- miibrito92: found where the microphone is wired and what powers it (patches 0043 and 0044)
- Arch Linux ARM, KDE, Mesa, U-Boot and Linux upstream

## License

See [LICENSE](LICENSE). In short, rtshell and the scripts and docs in this repository are MIT-licensed. Each patch is
under the license of the project it modifies (Linux: GPL-2.0, Mesa and Smithay: MIT, KDE: LGPL/GPL). No third-party
binaries or firmware are included: `fetch-sources.sh` downloads the upstream trees (including fusee-tools'
NVIDIA `nvflash` binaries) from their original locations.

This project is not affiliated with Microsoft. Surface and Windows are trademarks of Microsoft.
