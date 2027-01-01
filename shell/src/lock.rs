//! Session lock, core side (DESKTOP-SHELL.md Phase 8 design). The core owns the fact "locked": while it is
//! set, frames hold only the cursor and the overlay's top layers (the lock scene), apps get no input, no
//! keyboard focus and no frame callbacks, and every touch, click and key goes to the overlay. The overlay
//! owns the lock screen's look and the password check; it alone ends the lock (`Request::Unlock`).
//!
//! The guest (DESKTOP-SHELL.md "annex over the lock screen"): an app named in `[lock] show_apps` that was in
//! front when the session locked by itself is drawn instead of the lock scene and gets touches. The session is
//! locked all the same. [`State::lock_guest`] decides it anew for every frame and every input event; when it
//! says no, everything is as without a guest.

use smithay::{
    desktop::Window,
    input::pointer::MotionEvent,
    utils::SERIAL_COUNTER,
};
use tracing::{info, warn};

use crate::{overlay::LockReason, state::State};

#[derive(Default)]
pub struct LockState {
    pub locked: bool,
    /// The app that had keyboard focus (given back on unlock if it still exists).
    focus: Option<Window>,
    /// A frame with the lock drawn was queued; its vblank is reported to the overlay.
    pub frame_queued: bool,
    /// The lock was drawn and presented at least once since locking.
    pub presented: bool,
    /// The app that may be shown over this lock.
    guest: Option<Window>,
    /// The lock screen is up over the guest (the user wants to leave it).
    revealed: bool,
    /// The user asked to leave the guest for Home: go there after the unlock.
    leave: bool,
    /// The guest was drawn in the last frame.
    guest_drawn: bool,
}

impl LockState {
    /// The app that gets keyboard focus on unlock (a window focused by the policy while locked).
    pub fn set_focus_after(&mut self, w: Option<Window>) {
        self.focus = w;
    }
}

impl State {
    pub fn locked(&self) -> bool {
        self.lock.locked
    }

    /// The app to show over the lock now. `None`: not locked, or the lock screen is what is shown. The app must
    /// still be all there is on screen: a window gone, shrunk or joined by another brings the lock screen.
    pub fn lock_guest(&self) -> Option<Window> {
        if !self.lock.locked || self.lock.revealed || self.greeter {
            return None;
        }
        self.lock.guest.clone().filter(|w| self.only_window_shown(w))
    }

    fn only_window_shown(&self, w: &Window) -> bool {
        let mut shown = self.space.elements();
        let only = shown.next() == Some(w) && shown.next().is_none();
        let covers = self.output_geometry().is_some_and(|o| self.space.element_geometry(w).is_some_and(|g| g.contains_rect(o)));
        only && covers && self.switch.is_none() && self.overview.is_none()
    }

    /// The window a lock for `reason` leaves on screen (asked before locking).
    fn guest_for(&self, reason: LockReason) -> Option<Window> {
        if reason == LockReason::User || self.greeter {
            return None;
        }
        let w = self.space.elements().next()?;
        let id = crate::state::window_app_id(w)?;
        (self.config.lock.show_apps.contains(&id) && self.only_window_shown(w)).then(|| w.clone())
    }

    /// Before a frame: who is drawn, told to the overlay.
    pub fn lock_frame_guest(&mut self) -> Option<Window> {
        let guest = self.lock_guest();
        if let Some(o) = self.overlay.as_mut() {
            o.lock_behind(guest.is_some());
        }
        if std::mem::replace(&mut self.lock.guest_drawn, guest.is_some()) != guest.is_some() {
            if self.lock.locked {
                info!(guest = guest.is_some(), "app shown over the lock screen");
                if guest.is_none() {
                    // An app that held idle off until now: the lock screen's time starts here.
                    self.idle.last = std::time::Instant::now();
                }
            }
            // The idle times differ (`lock_blank`).
            self.idle_arm();
        }
        guest
    }

    /// The user wants to leave the guest: the lock screen comes up, ready for the password.
    pub fn lock_reveal(&mut self, leave: bool) {
        if self.lock_guest().is_none() {
            return;
        }
        // The app's touches end, as do the gestures (while the guest still counts as shown).
        self.touch_cancel();
        self.lock.revealed = true;
        self.lock.leave = leave;
        if let Some(o) = self.overlay.as_mut() {
            o.lock_reveal();
        }
        self.handle_overlay_requests();
        self.queue_redraw();
        self.idle_arm();
    }

    /// The lock screen's curtain dropped without an unlock: back to the guest, if there is one.
    pub fn lock_rested(&mut self) {
        if std::mem::take(&mut self.lock.revealed) {
            self.lock.leave = false;
            self.queue_redraw();
            self.idle_arm();
        }
    }

    /// Lock the session. Refused (with a warning) when the overlay has no lock screen.
    pub fn lock_session(&mut self, reason: LockReason) {
        if self.lock.locked {
            if reason == LockReason::User {
                // Asked for the lock screen itself.
                self.lock.guest = None;
            }
            // Already locked: let the overlay react (e.g. drop the curtain again before sleep).
            if let Some(o) = self.overlay.as_mut() {
                o.lock(reason);
            }
            self.queue_redraw();
            self.lock_blank_presented();
            return;
        }
        if !self.overlay.as_mut().is_some_and(|o| o.lock(reason)) {
            warn!(?reason, "lock refused: the shell UI has no lock screen");
            return;
        }
        info!(?reason, "session locked");
        // Every touch in progress ends (apps get a cancel), the Overview closes, focus goes away. Done before
        // `locked` is set: from then on all input goes to the lock screen.
        self.touch_cancel();
        if self.overview_takes_touches() {
            self.leave_overview();
        }
        self.lock.guest = self.guest_for(reason);
        self.lock.revealed = false;
        self.lock.leave = false;
        self.lock.locked = true;
        self.lock.presented = false;
        self.lock.frame_queued = false;
        self.lock.focus = self.focused_window();
        if let Some(kb) = self.seat.get_keyboard() {
            kb.set_focus(self, None, SERIAL_COUNTER.next_serial());
        }
        let pointer = self.pointer.clone();
        let event = MotionEvent { location: pointer.current_location(), serial: SERIAL_COUNTER.next_serial(), time: smithay::backend::input::InputTime::now() };
        pointer.motion(self, None, &event);
        pointer.frame(self);
        self.set_app_text_input(None);
        self.handle_overlay_requests();
        self.queue_redraw();
        // The lock screen blanks sooner (`[idle] lock_blank`).
        self.idle_arm();
        self.lock_blank_presented();
    }

    /// While the output is off nothing can be presented and nothing unlocked is shown: a lock waiting for
    /// its frame (sleep) may go ahead at once.
    pub fn lock_blank_presented(&mut self) {
        if self.idle.blank() && let Some(o) = self.overlay.as_mut() {
            o.lock_presented();
            self.handle_overlay_requests();
        }
    }

    /// End the lock (the overlay checked the password, or logind said so).
    pub fn unlock_session(&mut self) {
        if !self.lock.locked {
            return;
        }
        if self.greeter {
            // Fail-closed: the login screen has nothing behind it to show.
            tracing::warn!("greeter mode: unlock refused");
            return;
        }
        info!("session unlocked");
        self.lock.locked = false;
        self.lock.frame_queued = false;
        self.lock.guest = None;
        self.lock.revealed = false;
        let leave = std::mem::take(&mut self.lock.leave);
        let focus = self.lock.focus.take().filter(|w| self.toplevels.iter().any(|t| &t.window == w));
        if let Some(w) = focus
            && self.space.elements().any(|e| e == &w)
        {
            let surface = crate::winconf::surface(&w);
            if let Some(kb) = self.seat.get_keyboard() {
                kb.set_focus(self, surface, SERIAL_COUNTER.next_serial());
            }
        }
        self.refresh_pointer_focus();
        self.sync_apps_shown();
        self.queue_redraw();
        self.idle_arm();
        if leave && self.space.elements().next().is_some() {
            self.toggle_home();
        }
    }

    /// After a vblank: if the frame it showed had the lock in it, tell the overlay (once per lock).
    pub fn lock_frame_presented(&mut self) {
        if !std::mem::take(&mut self.lock.frame_queued) || !self.lock.locked {
            return;
        }
        if !self.lock.presented {
            self.lock.presented = true;
            info!("lock screen presented");
        }
        if let Some(o) = self.overlay.as_mut() {
            o.lock_presented();
        }
        self.handle_overlay_requests();
    }
}
