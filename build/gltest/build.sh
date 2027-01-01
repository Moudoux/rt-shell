#!/bin/sh
# Cross-build gltest for the Surface (armv7h) in the Mesa build image.
set -e
cd "$(dirname "$0")"
# the owner of this directory as the container sees it (rootless Docker: root)
# shellcheck disable=SC2016 # expanded in the container
docker run --rm --platform linux/arm/v7 -u root -v "$PWD":/g srt-mesa-build \
  sh -c 'cat > /tmp/b.sh <<"EOF"
set -e
gcc -O2 -Wall -o /g/gltest /g/gltest.c -lEGL -lGLESv2
gcc -O2 -Wall -o /g/shadercheck /g/shadercheck.c -lEGL -lOpenGL
gcc -O2 -Wall -I/usr/include/libdrm -o /g/dmabuftest /g/dmabuftest.c -lEGL -lGLESv2 -lgbm
gcc -O2 -Wall -o /g/batchtest /g/batchtest.c -lEGL -lGLESv2 -lgbm
gcc -O2 -Wall -o /g/fillbench /g/fillbench.c -lEGL -lGLESv2
gcc -O2 -Wall -o /g/stenciltest /g/stenciltest.c -lEGL -lGLESv2
EOF
if [ "$(stat -c %u /g)" = 0 ]; then sh /tmp/b.sh; else runuser -u alarm -- sh /tmp/b.sh; fi'
file gltest shadercheck stenciltest
