//! Scanout-only elements for buffers the GPU cannot sample (core layer; DESKTOP-SHELL.md "annex support").
//!
//! tegra_vde's YU12 dmabufs (annex's decoded frames) can only be shown on a KMS plane: grate has no YUV
//! sampling, so `WaylandSurfaceRenderElement::from_surface` would fail its GL import (and retry it every
//! frame). A surface holding such a buffer gets a [`ScanoutElement`] instead: its underlying storage is the
//! wl_buffer, so `DrmCompositor` can put it on the overlay plane (an underlay with a hole punched into the
//! primary, backend/udev.rs). When it has to be composited (no plane free, a switch animation, the Overview,
//! a screenshot) it draws black.

use smithay::{
    backend::{
        allocator::{Buffer as _, Fourcc},
        renderer::{
            Color32F,
            element::{AsRenderElements, Element, Id, Kind, RenderElement, UnderlyingStorage, surface::WaylandSurfaceRenderElement},
            gles::{GlesError, GlesFrame, GlesRenderer},
            utils::{Buffer as SurfaceBuffer, CommitCounter, DamageSet, OpaqueRegions, RendererSurfaceStateUserData},
        },
    },
    desktop::{PopupManager, Window, WindowSurface},
    reexports::wayland_server::protocol::{wl_buffer::WlBuffer, wl_surface::WlSurface},
    utils::{Buffer, Logical, Physical, Point, Rectangle, Scale, Size, Transform, user_data::UserDataMap},
    wayland::{
        compositor::{TraversalAction, with_surface_tree_downward},
        dmabuf::get_dmabuf,
        seat::WaylandFocus,
    },
};

/// A buffer only a plane can show: a YU12 dmabuf.
pub fn is_scanout_only(buffer: &WlBuffer) -> bool {
    get_dmabuf(buffer).is_ok_and(|d| d.format().code == Fourcc::Yuv420)
}

/// A surface's buffer, shown on a plane or drawn black.
#[derive(Debug)]
pub struct ScanoutElement {
    id: Id,
    commit: CommitCounter,
    location: Point<f64, Physical>,
    size: Size<i32, Physical>,
    src: Rectangle<f64, Buffer>,
    transform: Transform,
    /// None: composite only (scaled by a switch or the Overview): never offered to a plane.
    buffer: Option<SurfaceBuffer>,
    alpha: f32,
}

impl ScanoutElement {
    /// The same element, scaled by `factor` about `origin` and then moved by `offset` (what
    /// `RescaleRenderElement` + `RelocateRenderElement` do to a surface): drawn black, never on a plane
    /// (the planes cannot scale freely and the switch/Overview pose changes every frame).
    pub fn scaled(mut self, origin: Point<i32, Physical>, factor: f64, offset: Point<i32, Physical>) -> Self {
        let loc = self.location.to_i32_round::<i32>();
        let rel = loc - origin;
        let new_loc = origin + Point::from(((rel.x as f64 * factor).round() as i32, (rel.y as f64 * factor).round() as i32)) + offset;
        self.size = Size::from(((self.size.w as f64 * factor).round() as i32, (self.size.h as f64 * factor).round() as i32));
        self.location = new_loc.to_f64();
        self.buffer = None;
        self
    }
}

impl Element for ScanoutElement {
    fn id(&self) -> &Id {
        &self.id
    }
    fn current_commit(&self) -> CommitCounter {
        self.commit
    }
    fn src(&self) -> Rectangle<f64, Buffer> {
        self.src
    }
    fn transform(&self) -> Transform {
        self.transform
    }
    fn geometry(&self, _scale: Scale<f64>) -> Rectangle<i32, Physical> {
        Rectangle::new(self.location.to_i32_round(), self.size)
    }
    fn damage_since(&self, scale: Scale<f64>, commit: Option<CommitCounter>) -> DamageSet<i32, Physical> {
        // A video frame changes everywhere: any new commit damages the whole element.
        if commit == Some(self.commit) {
            DamageSet::default()
        } else {
            DamageSet::from_slice(&[Rectangle::from_size(self.geometry(scale).size)])
        }
    }
    fn opaque_regions(&self, scale: Scale<f64>) -> OpaqueRegions<i32, Physical> {
        // Opaque (YUV has no alpha): required for an underlay, and lets the renderer skip what is below.
        if self.alpha < 1.0 {
            return OpaqueRegions::default();
        }
        OpaqueRegions::from_slice(&[Rectangle::from_size(self.geometry(scale).size)])
    }
    fn alpha(&self) -> f32 {
        self.alpha
    }
    fn kind(&self) -> Kind {
        // Overlay/underlay planes only take scanout candidates.
        if self.buffer.is_some() { Kind::ScanoutCandidate } else { Kind::Unspecified }
    }
}

impl RenderElement<GlesRenderer> for ScanoutElement {
    fn draw(
        &self,
        frame: &mut GlesFrame<'_, '_>,
        _src: Rectangle<f64, Buffer>,
        dst: Rectangle<i32, Physical>,
        damage: &[Rectangle<i32, Physical>],
        _opaque_regions: &[Rectangle<i32, Physical>],
        _cache: Option<&UserDataMap>,
    ) -> Result<(), GlesError> {
        frame.draw_solid(dst, damage, Color32F::new(0.0, 0.0, 0.0, self.alpha))
    }
    fn underlying_storage(&self, _renderer: &mut GlesRenderer) -> Option<UnderlyingStorage<'_>> {
        self.buffer.as_ref().map(UnderlyingStorage::Wayland)
    }
}

/// A surface tree's element: a normal (GL-imported) surface or a scanout-only one.
pub enum TreeElement {
    Surface(WaylandSurfaceRenderElement<GlesRenderer>),
    Video(ScanoutElement),
}

/// Whether any surface of the window's tree (subsurfaces included: waylandsink shows the video on one)
/// holds a scanout-only buffer.
pub fn has_scanout_only(window: &Window) -> bool {
    let Some(surface) = window.wl_surface() else { return false };
    if !matches!(window.underlying_surface(), WindowSurface::Wayland(_)) {
        return false;
    }
    let found = std::cell::Cell::new(false);
    with_surface_tree_downward(
        &surface,
        (),
        |_, _, _| if found.get() { TraversalAction::Break } else { TraversalAction::DoChildren(()) },
        |_, states, _| {
            if let Some(data) = states.data_map.get::<RendererSurfaceStateUserData>() {
                if data.lock().unwrap().buffer().is_some_and(|b| is_scanout_only(b)) {
                    found.set(true);
                }
            }
        },
        |_, _, _| !found.get(),
    );
    found.get()
}

/// A window's elements, front to back, like `Window::render_elements` but with a [`ScanoutElement`] for
/// each surface that holds a scanout-only buffer. Windows without one take Smithay's path unchanged.
pub fn window_elements(
    renderer: &mut GlesRenderer,
    window: &Window,
    location: Point<i32, Physical>,
    scale: Scale<f64>,
    alpha: f32,
) -> Vec<TreeElement> {
    if !has_scanout_only(window) {
        return AsRenderElements::<GlesRenderer>::render_elements::<WaylandSurfaceRenderElement<GlesRenderer>>(
            window, renderer, location, scale, alpha,
        )
        .into_iter()
        .map(TreeElement::Surface)
        .collect();
    }
    let Some(surface) = window.wl_surface() else { return Vec::new() };
    let mut out = Vec::new();
    for (popup, popup_offset) in PopupManager::popups_for_surface(&surface) {
        let offset: Point<i32, Logical> = window.geometry().loc + popup_offset - popup.geometry().loc;
        tree_elements(renderer, popup.wl_surface(), location + offset.to_physical_precise_round(scale), scale, alpha, &mut out);
    }
    tree_elements(renderer, &surface, location, scale, alpha, &mut out);
    out
}

/// Smithay's `render_elements_from_surface_tree`, with the scanout-only substitution.
fn tree_elements(
    renderer: &mut GlesRenderer,
    surface: &WlSurface,
    location: Point<i32, Physical>,
    scale: Scale<f64>,
    alpha: f32,
    out: &mut Vec<TreeElement>,
) {
    with_surface_tree_downward(
        surface,
        location.to_f64(),
        |_, states, location| {
            let view = states.data_map.get::<RendererSurfaceStateUserData>().and_then(|d| d.lock().unwrap().view());
            match view {
                Some(view) => TraversalAction::DoChildren(*location + view.offset.to_f64().to_physical(scale)),
                None => TraversalAction::SkipChildren,
            }
        },
        |surface, states, location| {
            let Some(data) = states.data_map.get::<RendererSurfaceStateUserData>() else { return };
            let video = {
                let data = data.lock().unwrap();
                let Some(view) = data.view() else { return };
                let location = *location + view.offset.to_f64().to_physical(scale);
                match (data.buffer(), data.buffer_size()) {
                    (Some(buffer), Some(buffer_size)) if is_scanout_only(buffer) => {
                        let size = ((view.dst.to_f64().to_physical(scale).to_point() + location).to_i32_round::<i32>()
                            - location.to_i32_round())
                        .to_size();
                        Some(ScanoutElement {
                            id: Id::from_wayland_resource(surface),
                            commit: data.current_commit(),
                            location,
                            size,
                            src: view.src.to_buffer(data.buffer_scale() as f64, data.buffer_transform(), &buffer_size.to_f64()),
                            transform: data.buffer_transform(),
                            buffer: Some(buffer.clone()),
                            alpha,
                        })
                    }
                    _ => None,
                }
            };
            if let Some(v) = video {
                out.push(TreeElement::Video(v));
                return;
            }
            let Some(view) = data.lock().unwrap().view() else { return };
            let location = *location + view.offset.to_f64().to_physical(scale);
            match WaylandSurfaceRenderElement::from_surface(renderer, surface, states, location, alpha, Kind::Unspecified) {
                Ok(Some(e)) => out.push(TreeElement::Surface(e)),
                Ok(None) => {}
                Err(err) => tracing::warn!(%err, "cannot import surface"),
            }
        },
        |_, _, _| true,
    );
}
