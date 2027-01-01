#!/bin/bash
# Host side: builds mesa-grate inside the emulated armv7h container.
set -e
cd "$(dirname "$0")"
docker build --platform linux/arm/v7 -t srt-mesa-build . >/dev/null
mkdir -p pkg
# Build tree kept in work/ (mounted at /tmp/b, the path meson recorded), so rebuilds are incremental.
mkdir -p work
# With rootless Docker your files belong to root inside the container: build as that root (which is you, without
# privileges on the host) with makepkg's root check removed. Otherwise build as the image's user.
# shellcheck disable=SC2016 # expanded in the container
docker run --rm --platform linux/arm/v7 -u root \
  -v "$(cd ../.. && pwd)/sources/libre-tegra_mesa":/src/mesa:ro \
  -v "$PWD/work":/tmp/b \
  -v "$PWD":/pkg srt-mesa-build \
  bash -c 'set -e
    as="runuser -u alarm --"
    if [ "$(stat -c %u /tmp/b)" = 0 ]; then
      as=
      sed -i "s/if (( EUID == 0 )); then/if false; then/" /usr/bin/makepkg
    fi
    $as cp /pkg/PKGBUILD /tmp/b/
    cd /tmp/b
    $as env MAKEFLAGS="-j$(nproc)" PKGDEST=/pkg/pkg makepkg -f --nocheck --skipinteg'
ls -la pkg
