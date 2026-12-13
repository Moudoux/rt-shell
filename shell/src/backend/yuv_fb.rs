//! Framebuffers for YU12 client dmabufs (annex's decoded video; DESKTOP-SHELL.md "annex support").
//!
//! Smithay's GBM exporter imports a client dmabuf through `gbm_bo_import`, which goes through Mesa's
//! EGL/DRI image path: grate has no YUV formats there, so a 3-plane YU12 buffer would fail. This exporter
//! PRIME-imports each plane's fd on the DRM device and adds the framebuffer directly (as annex's own KMS
//! test did: pitches 1376/688/688, width 1366); every other buffer goes to the GBM exporter unchanged.

use std::{
    collections::HashMap,
    os::fd::AsFd,
    sync::{Arc, Mutex},
};

use smithay::{
    backend::{
        allocator::{
            Buffer, Format, Fourcc, Modifier,
            dmabuf::Dmabuf,
            gbm::GbmBuffer,
        },
        drm::{
            DrmDeviceFd, Framebuffer,
            exporter::{ExportBuffer, ExportFramebuffer, gbm::GbmFramebufferExporter},
            gbm::GbmFramebuffer,
        },
    },
    reexports::drm::{
        buffer::{Handle as BufferHandle, PlanarBuffer},
        control::{Device as ControlDevice, FbCmd2Flags, framebuffer},
    },
    wayland::dmabuf::get_dmabuf,
};
use tracing::{debug, warn};

/// GEM handles are per DRM file and not reference counted: two framebuffers of the same dmabuf share one,
/// so it is closed only when the last of them is gone.
type HandleRefs = Arc<Mutex<HashMap<u32, usize>>>;

#[derive(Debug, Clone)]
pub struct Exporter {
    gbm: GbmFramebufferExporter<DrmDeviceFd>,
    refs: HandleRefs,
}

impl Exporter {
    pub fn new(gbm: GbmFramebufferExporter<DrmDeviceFd>) -> Self {
        Exporter { gbm, refs: Default::default() }
    }
}

#[derive(Debug)]
pub enum Fb {
    Gbm(GbmFramebuffer),
    Yuv(YuvFramebuffer),
}

impl AsRef<framebuffer::Handle> for Fb {
    fn as_ref(&self) -> &framebuffer::Handle {
        match self {
            Fb::Gbm(f) => f.as_ref(),
            Fb::Yuv(f) => &f.fb,
        }
    }
}

impl Framebuffer for Fb {
    fn format(&self) -> Format {
        match self {
            Fb::Gbm(f) => f.format(),
            Fb::Yuv(f) => f.format,
        }
    }
}

#[derive(Debug)]
pub enum Error {
    Gbm(<GbmFramebufferExporter<DrmDeviceFd> as ExportFramebuffer<GbmBuffer>>::Error),
    Yuv(std::io::Error),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Gbm(e) => write!(f, "{e}"),
            Error::Yuv(e) => write!(f, "YU12 framebuffer: {e}"),
        }
    }
}

impl std::error::Error for Error {}

impl ExportFramebuffer<GbmBuffer> for Exporter {
    type Framebuffer = Fb;
    type Error = Error;

    fn add_framebuffer(
        &self,
        drm: &DrmDeviceFd,
        buffer: ExportBuffer<'_, GbmBuffer>,
        use_opaque: bool,
    ) -> Result<Option<Fb>, Error> {
        if let ExportBuffer::Wayland(wl) = &buffer {
            if let Ok(dmabuf) = get_dmabuf(wl) {
                if dmabuf.format().code == Fourcc::Yuv420 {
                    return YuvFramebuffer::new(drm, dmabuf, &self.refs)
                        .map(|f| Some(Fb::Yuv(f)))
                        .inspect_err(|e| warn!(%e, "cannot add a YU12 framebuffer"))
                        .map_err(Error::Yuv);
                }
            }
        }
        self.gbm
            .add_framebuffer(drm, buffer, use_opaque)
            .map(|f| f.map(Fb::Gbm))
            .map_err(Error::Gbm)
    }

    fn can_add_framebuffer(&self, buffer: &ExportBuffer<'_, GbmBuffer>) -> bool {
        self.gbm.can_add_framebuffer(buffer)
    }
}

#[derive(Debug)]
pub struct YuvFramebuffer {
    fb: framebuffer::Handle,
    format: Format,
    /// Distinct GEM handles of the planes (one if all planes share one dmabuf).
    handles: Vec<BufferHandle>,
    drm: DrmDeviceFd,
    refs: HandleRefs,
}

struct Planar<'a> {
    dmabuf: &'a Dmabuf,
    handles: [Option<BufferHandle>; 4],
}

impl PlanarBuffer for Planar<'_> {
    fn size(&self) -> (u32, u32) {
        (self.dmabuf.width(), self.dmabuf.height())
    }
    fn format(&self) -> Fourcc {
        Fourcc::Yuv420
    }
    fn modifier(&self) -> Option<Modifier> {
        // Tegra takes no-modifier framebuffers as linear; only LINEAR (or none) is accepted at import.
        None
    }
    fn pitches(&self) -> [u32; 4] {
        let mut p = [0; 4];
        for (i, s) in self.dmabuf.strides().enumerate().take(4) {
            p[i] = s;
        }
        p
    }
    fn handles(&self) -> [Option<BufferHandle>; 4] {
        self.handles
    }
    fn offsets(&self) -> [u32; 4] {
        let mut o = [0; 4];
        for (i, s) in self.dmabuf.offsets().enumerate().take(4) {
            o[i] = s;
        }
        o
    }
}

impl YuvFramebuffer {
    fn new(drm: &DrmDeviceFd, dmabuf: &Dmabuf, refs: &HandleRefs) -> std::io::Result<Self> {
        let mut handles = [None; 4];
        let mut distinct = Vec::new();
        let mut fail = None;
        for (i, fd) in dmabuf.handles().enumerate().take(4) {
            match drm.prime_fd_to_buffer(fd.as_fd()) {
                Ok(h) => {
                    handles[i] = Some(h);
                    if !distinct.contains(&h) {
                        distinct.push(h);
                        *refs.lock().unwrap().entry(u32::from(h)).or_default() += 1;
                    }
                }
                Err(e) => {
                    fail = Some(e);
                    break;
                }
            }
        }
        let fb = match fail {
            Some(e) => Err(e),
            None => drm.add_planar_framebuffer(&Planar { dmabuf, handles }, FbCmd2Flags::empty()),
        };
        let release = |drm: &DrmDeviceFd, distinct: &[BufferHandle]| release_handles(drm, distinct, refs);
        match fb {
            Ok(fb) => {
                debug!(?fb, w = dmabuf.width(), h = dmabuf.height(), "YU12 framebuffer");
                Ok(YuvFramebuffer {
                    fb,
                    format: Format { code: Fourcc::Yuv420, modifier: Modifier::Linear },
                    handles: distinct,
                    drm: drm.clone(),
                    refs: refs.clone(),
                })
            }
            Err(e) => {
                release(drm, &distinct);
                Err(e)
            }
        }
    }
}

fn release_handles(drm: &DrmDeviceFd, handles: &[BufferHandle], refs: &HandleRefs) {
    let mut refs = refs.lock().unwrap();
    for h in handles {
        let key = u32::from(*h);
        let n = refs.entry(key).or_insert(1);
        *n -= 1;
        if *n == 0 {
            refs.remove(&key);
            let _ = drm.close_buffer(*h);
        }
    }
}

impl Drop for YuvFramebuffer {
    fn drop(&mut self) {
        let _ = self.drm.destroy_framebuffer(self.fb);
        release_handles(&self.drm, &self.handles, &self.refs);
    }
}
