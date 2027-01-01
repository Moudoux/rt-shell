#!/bin/sh
# Host side: fetch Debian trixie's armhf Chromium, verify it against Debian's package index (SHA256), and
# install it on the Surface in ~/.local/opt/chromium (no dpkg, no sudo), with the wrapper in ~/.local/bin and
# the launcher in ~/.local/share/applications.
#   build/chromium/get-chromium.sh [fetch|deploy|all]      (default all)
# Layout on the Surface: ~/.local/opt/chromium/{chromium, *.pak, locales/, libEGL.so (ANGLE), ...} and
# lib/ with the four Debian libraries Arch ARM has no matching soname for (chromium-wrapper.sh adds it to LD_LIBRARY_PATH).
# Everything else Chromium links (nss, harfbuzz, dav1d, flac, gtk3, ...) resolves against Arch's packages.
# A minimal image lacks some: sudo pacman -S --needed at-spi2-core dav1d libxcomposite libxdamage openjpeg2 gtk3
set -eu
HOST=${SURFACE:-alarm@surface-rt}
HERE=$(cd "$(dirname "$0")" && pwd)
C=$HERE/cache
SUITE=trixie
PKGS="chromium chromium-common libjpeg62-turbo libminizip1t64 libopenh264-8 libxnvctrl0"
step=${1:-all}

if [ "$step" = fetch ] || [ "$step" = all ]; then
  mkdir -p "$C/debs"
  curl -sfL --max-time 300 "https://deb.debian.org/debian/dists/$SUITE/main/binary-armhf/Packages.xz" | xz -dc > "$C/$SUITE-main.Packages"
  python3 - "$C" $PKGS <<'EOF'
import hashlib, os, re, subprocess, sys
c, want = sys.argv[1], sys.argv[2:]
for st in open(f"{c}/trixie-main.Packages", encoding="utf-8").read().split("\n\n"):
    m = re.search(r"^Package: (.*)$", st, re.M)
    if not m or m[1] not in want:
        continue
    g = lambda k: re.search(rf"^{k}: (.*)$", st, re.M)[1]
    out = f"{c}/debs/{os.path.basename(g('Filename'))}"
    sha = lambda: os.path.exists(out) and hashlib.sha256(open(out, "rb").read()).hexdigest() == g("SHA256")
    if not sha():
        subprocess.run(["curl", "-sfL", "--max-time", "600", "https://deb.debian.org/debian/" + g("Filename"), "-o", out], check=True)
    if not sha():
        sys.exit(f"SHA256 mismatch: {out}")
    print(f"{m[1]} {g('Version')} ok")
    want.remove(m[1])
if want:
    sys.exit(f"not in the index: {want}")
EOF
  rm -rf "$C/x" "$C/stage"; mkdir -p "$C/x" "$C/stage/chromium/lib"
  for d in "$C"/debs/*.deb; do bsdtar -xOf "$d" 'data.tar.*' | bsdtar -xf - -C "$C/x"; done
  cp -a "$C"/x/usr/lib/chromium/. "$C/stage/chromium/"
  cp -a "$C"/x/usr/lib/arm-linux-gnueabihf/*.so* "$C/stage/chromium/lib/"
  # Not needed at run time: Vulkan validation layer, mock ICD, link-time .TOC files (-18 MB).
  rm -f "$C"/stage/chromium/libVkLayer_khronos_validation.so "$C"/stage/chromium/libVkICD_mock_icd.so "$C"/stage/chromium/*.TOC
  du -sh "$C/stage/chromium"
fi

if [ "$step" = deploy ] || [ "$step" = all ]; then
  tar -C "$C/stage" -cf - chromium | ssh "$HOST" 'mkdir -p ~/.local/opt && rm -rf ~/.local/opt/chromium && tar -C ~/.local/opt -xf - && du -sh ~/.local/opt/chromium
    cd ~/.local/opt/chromium && if LD_LIBRARY_PATH=$PWD/lib ldd ./chromium | grep "not found"; then
      echo "Missing libraries. On the Surface: sudo pacman -S --needed at-spi2-core dav1d libxcomposite libxdamage openjpeg2 gtk3"
    fi
    LD_LIBRARY_PATH=$PWD/lib ./chromium --version'
  # shellcheck disable=SC2016 # $HOME is the tablet's
  ssh "$HOST" 'mkdir -p ~/.local/bin && cat > ~/.local/bin/chromium && chmod 755 ~/.local/bin/chromium' < "$HERE/chromium-wrapper.sh"
  # shellcheck disable=SC2016
  ssh "$HOST" 'mkdir -p ~/.local/share/applications && sed "s|@BIN@|$HOME/.local/bin|" > ~/.local/share/applications/chromium.desktop' < "$HERE/chromium.desktop"
fi
