#!/bin/sh
# Debian trixie Chromium 150 armhf (~/.local/opt/chromium, installed by build/chromium/get-chromium.sh) on grate.
# docs/GPU.md "Browsers". Installed on the Surface as ~/.local/bin/chromium.
#  - GLES 2 only: Chromium >= 150 falls back to software without GLES 3 unless FallbackToSWIfGLES3NotSupported is off.
#  - ANGLE passthrough shaders fail to link on grate (0 vertex texture units), so AllowANGLEPassthroughShaders is off.
#  - GPU sandbox: on. GpuPersistentCache is off because its SQLite fstat() fails inside the sandbox (Arch glibc does
#    fstat as statx, the GPU seccomp policy answers EPERM), which crashes the GPU process on purpose; on kernels
#    before 7.0.1-surface-rt-7 that crash (bkpt) spins forever instead. CHROMIUM_NO_GPU_SANDBOX=1 turns it off.
#  - Default: GPU compositing + GPU rasterization (Skia on grate; needs mesa-grate >= 26.2.3-32 for gl_FragCoord,
#    otherwise CSS box-shadows come out black or missing, and >= 26.2.3-33 for Gaussian blurs).
#    CHROMIUM_CPU_RASTER=1: rasterize on the CPU instead (everything drawn right, more CPU while scrolling).
O=$HOME/.local/opt/chromium
export LD_LIBRARY_PATH=$O/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}
if [ -n "$CHROMIUM_CPU_RASTER" ]; then RASTER=--disable-gpu-rasterization; else RASTER=--enable-gpu-rasterization; fi
SANDBOX=; [ -n "$CHROMIUM_NO_GPU_SANDBOX" ] && SANDBOX=--disable-gpu-sandbox
exec "$O/chromium" --ozone-platform=wayland --ignore-gpu-blocklist $RASTER $SANDBOX \
  --disable-features=FallbackToSWIfGLES3NotSupported,AllowANGLEPassthroughShaders,GpuPersistentCache \
  --no-default-browser-check --disable-pings --media-router=0 "$@"
