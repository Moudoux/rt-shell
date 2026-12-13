#!/bin/sh
# Surface RT: add annex to the [surface] repo and install it (with the full upgrade, as every [surface] deploy).
# Before, on the PC: build/repo/make-repo.sh, build/repo/check-updates.sh (must say SAFE), then copy
# build/repo/surface to /tmp/pkgs/srt/surface and this script to /tmp/pkgs/srt/ (REBUILD.md "Deploying").
# Run as root: sudo sh /tmp/pkgs/srt/install-annex.sh   (pacman asks before the transaction)
set -eu
S=/tmp/pkgs/srt/surface
[ "$(id -u)" = 0 ] || {
  echo "run with sudo"
  exit 1
}
if ! [ -f "$S/compat" ] || ! ls "$S"/annex-*-armv7h.pkg.tar.* >/dev/null 2>&1; then
  echo "$S incomplete (no compat or no annex package)"
  exit 1
fi

echo "== 1/3 [surface] repo: add the staged packages"
surface-repo-add "$S/compat" "$S"/*.pkg.tar.*

echo "== 2/3 upgrade and install annex (watch for 'surface-rt: WARNING ... not found' at the end)"
pacman -Syu --needed annex

echo "== 3/3 check"
pacman -Qk annex
test -x /usr/bin/annex
echo "Done. As alarm (not root), remove the hand-installed launcher: rm ~/.local/share/applications/annex.desktop"
