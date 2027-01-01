#!/bin/bash
# Fetch every upstream source tree this project builds from into sources/, pinned to the exact commits the
# published builds used, and apply the patches:
#   - third-party series (ThatzOkay/surface-rt-patches) are committed one patch per commit on a local
#     branch "surface-rt" (they have no From: header, so git am cannot be used);
#   - this project's own patches are applied on top and left uncommitted (git diff shows them).
# Re-running skips trees that already exist. No root needed. Shallow fetches: about 1.5 GB in total.
# Usage: ./fetch-sources.sh [--kde] [--kde-dev]
#   --kde      also fetch the Arch PKGBUILD repos for the optional KDE Plasma packages (rtshell doesn't need them)
#   --kde-dev  also fetch kwin and kirigami source trees with our patches applied (for patch development;
#              the package builds don't need them, they download release tarballs)
set -euo pipefail
cd "$(dirname "$0")"
top=$PWD
S=$top/sources
mkdir -p "$S"
kde=0 dev=0
for a in "$@"; do case $a in --kde) kde=1 ;; --kde-dev) dev=1 ;; *) echo "unknown option $a"; exit 2 ;; esac; done
GIT_ID=(-c user.name="fetch-sources" -c user.email="fetch-sources@localhost")

# fetch_from <dir> <url> <ref> <sha>: get <sha> from one server (tag or branch <ref> as fallback)
fetch_from() {
  local dir=$1 url=$2 ref=$3 sha=$4
  git -C "$dir" remote set-url origin "$url"
  git -C "$dir" fetch -q --depth 1 origin "$sha" 2>/dev/null && return
  git -C "$dir" fetch -q --depth 1 origin "$ref" 2>/dev/null || git -C "$dir" fetch -q --filter=blob:none origin "$ref" || return
  git -C "$dir" cat-file -e "$sha^{commit}" 2>/dev/null || git -C "$dir" fetch -q --filter=blob:none --unshallow origin "$ref"
}
# fetch <dir> <url> <ref> <sha> [mirror-url]...: shallow checkout of <sha> from the first server that has it, verified
fetch() {
  local dir=$S/$1 url=$2 ref=$3 sha=$4 name=$1 u
  shift 4
  if [ -d "$dir/.git" ]; then echo "== $name: exists, skipped"; return 1; fi
  echo "== $name ($ref, ${sha:0:12})"
  git init -q "$dir"
  git -C "$dir" remote add origin "$url"
  for u in "$url" "$@"; do
    if fetch_from "$dir" "$u" "$ref" "$sha" && git -C "$dir" cat-file -e "$sha^{commit}" 2>/dev/null; then break; fi
    echo "   $u: could not get ${sha:0:12}"
  done
  # Nothing fetched: remove the empty repository, or the next run would skip it as "exists".
  git -C "$dir" cat-file -e "$sha^{commit}" 2>/dev/null || { rm -rf "$dir"; echo "$name: no server has $sha"; exit 1; }
  git -C "$dir" -c advice.detachedHead=false checkout -q "$sha"
  [ "$(git -C "$dir" rev-parse HEAD)" = "$sha" ] || { echo "$name: HEAD is not $sha"; exit 1; }
}
# series <dir> <patch>...: apply third-party patches as one commit each on branch surface-rt
series() {
  local dir=$S/$1; shift
  git -C "$dir" checkout -q -b surface-rt
  for p in "$@"; do
    patch -s -p1 -d "$dir" < "$p"
    git -C "$dir" add -A
    git "${GIT_ID[@]}" -C "$dir" commit -q -m "From surface-rt-patches: ${p#"$S"/surface-rt-patches/patches/}"
  done
  echo "   $# upstream patches committed on branch surface-rt"
}
# ours <dir> <patch>...: apply this project's patches, uncommitted
ours() {
  local dir=$S/$1; shift
  for p in "$@"; do patch -s -p1 -d "$dir" < "$p"; done
  echo "   $# project patches applied (uncommitted)"
}

# ThatzOkay's Surface RT patches (kernel, Mesa grate, Bluetooth firmware extractor) first: others need them
if fetch surface-rt-patches https://github.com/ThatzOkay/surface-rt-patches main \
     3da3813a03918f4516bb2d5bab52f255c71b6b3f; then
  ours surface-rt-patches "$top"/build/bluetooth/surface-rt-patches-extractor-rt81-recovery.patch
fi
P=$S/surface-rt-patches/patches

# Kernel: libre-tegra v7.0.1-stable + surface-rt-patches 0001, 0002, 0023-0029 + ours 0030-0044
if fetch libre-tegra_linux https://codeberg.org/libre-tegra/linux refs/tags/v7.0.1-stable \
     bfffc6d6656e87f3de3aa4c09d852849081ef088 https://github.com/external-mirrors/libre-tegra-linux; then
  series libre-tegra_linux "$P"/0001-*.patch "$P"/0002-*.patch "$P"/002[3-9]-*.patch
  ours libre-tegra_linux "$top"/build/kernel/00[3-9][0-9]-*.patch
fi

# Mesa: libre-tegra grate-26.2.3 + surface-rt-patches mesa/0001-0019 + ours (build/mesa/grate-*.patch)
if fetch libre-tegra_mesa https://github.com/external-mirrors/libre-tegra-mesa grate-26.2.3 \
     2a7bf9cc5eb1b9ab07373c1814cd1320073af450 https://github.com/ThatzOkay/libre-tegra-mesa; then
  series libre-tegra_mesa "$P"/mesa/00*.patch
  ours libre-tegra_mesa "$top"/build/mesa/grate-26.2.3-35.patch
fi

# U-Boot: mainline, unmodified (surface-rt_defconfig)
fetch mainline-u-boot https://source.denx.de/u-boot/u-boot.git main \
  709a97a05df66e394f40d249105d0baade46f107 || true

# Fusée Gelée tools (fusee-launcher submodule, iROM payload sources, NVIDIA nvflash binaries)
if fetch Open-Surface-RT_fusee-tools https://github.com/Open-Surface-RT/fusee-tools master \
     4633b5e313f890120e94dad90e763c51acbcbefb; then
  git -C "$S/Open-Surface-RT_fusee-tools" submodule -q update --init --depth 1
  [ "$(git -C "$S/Open-Surface-RT_fusee-tools/fusee-launcher-new" rev-parse HEAD)" = e3fbcbb2cc8d5d8ba52de2adfaf1c2fa97a5bc2f ] \
    || { echo "fusee-launcher-new: unexpected submodule commit"; exit 1; }
  ours Open-Surface-RT_fusee-tools/fusee-launcher-new "$top"/build/fusee/fusee-launcher-prom21.patch
fi

# Smithay (Wayland compositor library) for rtshell (shell/, built with build/shell/build.sh): master at a
# pinned commit + ours (GLES2/grate fixes, X11 input focus for Xwayland)
if fetch smithay https://github.com/Smithay/smithay.git master \
     d09642ccba702c772f9a4837b78c63ce7f14229d; then
  ours smithay "$top"/build/shell/smithay-surface-rt.patch
fi

# Arch packaging repos for the optional KDE packages (build/kde/build.sh <name>). The fixups match these versions, but
# 6.8.4 was never built here: Plasma was dropped for rtshell. Last built and run: Plasma 6.8.2 / KF 6.31.
if [ $kde = 1 ]; then
  mkdir -p "$S/arch-pkgbuilds"
  while read -r n tag sha; do
    fetch "arch-pkgbuilds/$n" "https://gitlab.archlinux.org/archlinux/packaging/packages/$n.git" "refs/tags/$tag" "$sha" || true
  done <<'EOT'
discover 6.8.4-1 22d9cc14256cf15b72c4eaadc1549f59d7730811
flatpak-kcm 6.8.4-1 f1a2ccc6f4491153dca7cca8cbdac94590259d6a
kirigami 6.32.0-1 636092cb7007b78324fd26650fc44e3ca3824b08
kwin 6.8.4-1 646c11b0a65124eee9067616d4a2f4556f7020de
plasma-browser-integration 6.8.4-1 f9bcd8f401b39a1cb7e0ec5a4bf70ef30a4e5965
plasma-desktop 6.8.4-1 11299727a806295cb556747bfd3e5276103deaec
plasma-mobile 6.8.4-1 42503a4ef4ccfb2c3268d786e9df5351b461555a
plasma-nm 6.8.4-1 da7060e0ade5859ec46cd8ecbf91feadd17b527c
plasma-welcome 6.8.4-1 3b92784219fe024111e8c403714da846ae53ed27
purpose 6.32.0-1 30195a6fd6e4e7d5998bef1179cd8a6184fcbf6f
spectacle 1-6.8.4-1 5fda2b5e16135b3c1ff86980c0f7bdc06e18184c
EOT
fi

# KWin / Kirigami trees for patch development (build/kde/rebuild-kwin.sh, rebasing the fixup patches)
if [ $dev = 1 ]; then
  fetch kwin https://invent.kde.org/plasma/kwin.git refs/tags/v6.8.2 f130ab33c8e6f3b9d728aade87836086ae9a8ed4 \
    && { git -C "$S/kwin" checkout -q -b surface-rt; ours kwin "$top"/build/kde/fixups/kwin-surface-rt-gles2.patch; }
  fetch kirigami https://invent.kde.org/frameworks/kirigami.git refs/tags/v6.31.0 eecf183a956fdbfbf331c0ef61fd6e35220d4275 \
    && ours kirigami "$top"/build/kde/fixups/kirigami-icon-plain.patch
fi
echo "Done: sources/ is ready."
