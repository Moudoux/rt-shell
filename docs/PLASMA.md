# KDE Plasma (optional, no longer maintained)

Plasma 6 was this project's desktop before rtshell. It ran at about 60 fps on a patched KWin, but it was heavy for 2 GB of
RAM: the SDDM login screen alone used about 350 MB, against about 210 MB for the whole rtshell desktop. It was dropped in
December 2026.

The patches and build scripts are kept. **The last versions built and run were Plasma 6.8.2 and KDE Frameworks 6.31.** The
PKGBUILD pins and fixups have since moved to 6.8.4 / 6.32: the patches apply, but nobody has built them. Follow
[INSTALL.md](INSTALL.md) up to step 9 and "Adding Plasma back" in [REBUILD.md](../build/repo/REBUILD.md), then this page.

## Building the packages (PC)

```sh
./fetch-sources.sh --kde
build/kde/build.sh purpose kirigami kwin plasma-nm plasma-desktop spectacle plasma-welcome \
                   plasma-mobile discover plasma-browser-integration flatpak-kcm
build/repo/make-repo.sh    # then deploy as in REBUILD.md
scp build/kde/deploy/install-plasma.sh $SURFACE:/tmp/pkgs/
```

The KDE builds run each Arch PKGBUILD (pinned in `sources/arch-pkgbuilds/`) in an armv7h container. Our
per-package changes are applied from `build/kde/fixups/<name>.sh`. Logs go to `build/kde/logs/<name>.log`.
kwin takes about 55 min, plasma-desktop about 28 min, the rest 8-33 min each. `build/kde/ccache` speeds up
rebuilds.

Why these packages:

- **kwin** gets a GLES 2.0/grate patch.
- **kirigami** gets a cheaper icon shader.
- **plasma-desktop** drops a popup workaround that cost 0.5 s of CPU per launcher open.
- **plasma-nm, purpose, spectacle, plasma-welcome, plasma-mobile, discover, plasma-browser-integration and
  flatpak-kcm** are stale (5.27) or missing in Arch Linux ARM armv7h.
- **Never install `plasma-meta` from the repo**: it is 5.27.

## Installing (tablet)

```sh
sudo bash /tmp/pkgs/install-plasma.sh   # repo packages + ours from [surface] (~370 packages, ~330 MB)
```

Settings that matter on this hardware:

- **Text shaders:** `QSG_DISTANCEFIELD_ANTIALIASING=gray` is set system-wide by surface-rt-tools
  (`/usr/lib/environment.d/50-surface-rt.conf`). Qt's subpixel text shaders are too long for the GPU.
- **SDDM:** Wayland greeter on our KWin with the plasma-keyboard on-screen keyboard
  (`build/repo/surface-rt-tools/sddm-surface-rt.conf`, goes to `/etc/sddm.conf.d/10-surface-rt.conf`). Enable it with
  `sudo systemctl enable --now sddm`.
- **On-screen keyboard in the session:** in `~/.config/kwinrc` add
  ```ini
  [Wayland]
  InputMethod=/usr/share/applications/org.kde.plasma.keyboard.desktop
  ```
- **Rounded corners off** (KWin's rounded-corner shader is costly on this GPU): in `~/.config/breezerc` add
  ```ini
  [Common]
  RoundedCorners=false
  ```
- **CPU frequency response:** `sudo install -m644 /tmp/pkgs/surface-rt-cpufreq.conf /etc/tmpfiles.d/`. With it,
  ondemand reacts at 25 % load, so window moves stay near 60 FPS.
- Make sure `alarm` is in the `video` and `render` groups (`install-plasma.sh` checks this).

The first session can also be started by hand from a text console (Ctrl+Alt+F2) with
`build/kde/deploy/start-plasma-test.sh`. It logs to `~/plasma-<n>.log`. Run it with `NO_GL_OVERRIDE=1`,
because our KWin no longer needs the GL extension override.
