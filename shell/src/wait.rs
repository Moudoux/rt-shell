//! The dark wait (DESKTOP-SHELL.md "The dark wait"): an app shown over the lock (the lock's guest, annex) put
//! the system to sleep because its PC went to sleep. The system can then wake with nobody there: the PC's magic
//! packet, or the access point dropped us (it changes channel at night). Asleep without Wi-Fi nothing could wake
//! it any more, so from such a sleep it comes back with the screen off and waits:
//! - the app reaches its PC (it takes its idle inhibitor): screen on
//! - the Wi-Fi is back, but no PC within `PC_GRACE`: sleep again, which arms the Wi-Fi wake
//! - no Wi-Fi within `GIVE_UP`: sleep anyway
//! - any input (key, power button, touch, lid opened): screen on, the wait is over
//!
//! The screen goes off before the sleep already, with the idle stage at `Sleep`: so input wakes it as from any
//! idle sleep (`State::idle_wake`, which ends the wait), and the idle timer has no stage left.

use std::time::{Duration, Instant};

use smithay::reexports::calloop::{
    RegistrationToken,
    timer::{TimeoutAction, Timer},
};
use tracing::{info, warn};

use crate::{overlay::IdleStage, state::State};

/// With Wi-Fi, how long the app gets to reach its PC. A PC that woke us is up already, and keeps sending magic
/// packets for 60 s.
const PC_GRACE: Duration = Duration::from_secs(60);
/// Without Wi-Fi, how long to stay awake. A channel with weather radar takes the access point 10 minutes.
const GIVE_UP: Duration = Duration::from_secs(30 * 60);
/// Without Wi-Fi, how often to ask for a scan (NetworkManager alone scans less and less often).
const SCAN_EVERY: Duration = Duration::from_secs(60);
/// A sleep that was asked for and hasn't begun by then is asked for again.
const ASK_AGAIN: Duration = Duration::from_secs(60);
const TICK: Duration = Duration::from_secs(1);

#[derive(Default)]
pub struct WaitState {
    /// The sleep that is coming, or that we are in or back from, is one to wait after.
    armed: bool,
    /// Awake and waiting.
    run: Option<Run>,
    timer: Option<RegistrationToken>,
}

impl WaitState {
    pub fn armed(&self) -> bool {
        self.armed
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Wait,
    Scan,
    Sleep(Why),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Why {
    NoPc,
    NoWifi,
}

/// One wait, from the resume on.
struct Run {
    since: Instant,
    /// Since when the Wi-Fi is connected without a break.
    online: Option<Instant>,
    scanned: Option<Instant>,
    asked: Option<Instant>,
}

impl Run {
    fn new(now: Instant) -> Run {
        Run { since: now, online: None, scanned: None, asked: None }
    }

    fn step(&mut self, now: Instant, online: bool) -> Step {
        let past = |t: Option<Instant>, d: Duration| t.is_none_or(|t| now.saturating_duration_since(t) >= d);
        self.online = online.then(|| self.online.unwrap_or(now));
        let why = match self.online {
            Some(t) if past(Some(t), PC_GRACE) => Some(Why::NoPc),
            None if past(Some(self.since), GIVE_UP) => Some(Why::NoWifi),
            _ => None,
        };
        if let Some(why) = why {
            if past(self.asked, ASK_AGAIN) {
                self.asked = Some(now);
                return Step::Sleep(why);
            }
        } else if !online && past(self.scanned, SCAN_EVERY) {
            self.scanned = Some(now);
            return Step::Scan;
        }
        Step::Wait
    }
}

impl State {
    /// The system is about to sleep; `ours`: we asked for it (power button, idle, Control Center, this wait).
    pub fn wait_sleep_begins(&mut self, ours: bool) {
        self.wait_stop();
        if !self.wait.armed {
            // A closed lid sleeps too, and not because of a PC.
            if ours || self.lid_closed || self.lock_guest().is_none() {
                return;
            }
            info!("wait: asleep with the app's PC, the screen stays off at the next wake");
            self.wait.armed = true;
        }
        self.idle_sleep_dark();
    }

    /// The system is awake again (or the sleep failed).
    pub fn wait_resumed(&mut self) {
        if !self.wait.armed {
            return self.idle_wake();
        }
        info!("wait: awake, screen off until the app has its PC");
        self.wait_stop();
        self.wait.run = Some(Run::new(Instant::now()));
        match self.loop_handle.insert_source(Timer::from_duration(TICK), |_, _, state| state.wait_tick()) {
            Ok(t) => self.wait.timer = Some(t),
            Err(err) => {
                warn!(%err, "wait timer");
                self.idle_wake();
            }
        }
    }

    /// The screen comes on (`idle_wake`): no more waiting.
    pub fn wait_cancel(&mut self) {
        if std::mem::take(&mut self.wait.armed) {
            info!(waited_s = self.wait.run.as_ref().map(|r| r.since.elapsed().as_secs()), "wait: over, screen on");
        }
        self.wait_stop();
    }

    /// The app took its idle inhibitor: it has its PC.
    pub fn wait_app_connected(&mut self) {
        if self.wait.run.is_some() {
            info!("wait: the app has its PC");
            self.idle_wake();
        }
    }

    fn wait_stop(&mut self) {
        self.wait.run = None;
        if let Some(t) = self.wait.timer.take() {
            self.loop_handle.remove(t);
        }
    }

    fn wait_tick(&mut self) -> TimeoutAction {
        // This timer's token: whatever ends the wait below must not remove the running timer.
        let me = self.wait.timer.take();
        if self.wait.run.is_some() && self.lock_guest().is_none() {
            info!("wait: the app is gone");
            self.idle_wake();
        }
        let wifi = self.overlay.as_ref().map(|o| o.wifi_status()).unwrap_or_default();
        let Some(run) = self.wait.run.as_mut() else { return TimeoutAction::Drop };
        let was = run.online.is_some();
        let step = run.step(Instant::now(), wifi.connected);
        let waited_s = run.since.elapsed().as_secs();
        if was != wifi.connected {
            info!(connected = wifi.connected, waited_s, "wait: Wi-Fi");
        }
        match step {
            Step::Wait => {}
            Step::Scan => {
                info!(waited_s, in_range = wifi.in_range, saved = wifi.saved, "wait: no Wi-Fi, scanning");
                if let Some(o) = self.overlay.as_mut() {
                    o.wifi_scan();
                }
            }
            Step::Sleep(why) => {
                info!(?why, waited_s, "wait: back to sleep");
                let level = self.config.idle.dim_level;
                if let Some(o) = self.overlay.as_mut() {
                    o.idle(IdleStage::Sleep, level);
                }
            }
        }
        self.wait.timer = me;
        TimeoutAction::ToDuration(TICK)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tick once a second from `from` to `to`; the steps that were not `Wait`, with their times.
    fn ticks(r: &mut Run, t0: Instant, from: u64, to: u64, online: bool) -> Vec<(u64, Step)> {
        (from..to)
            .map(|s| (s, r.step(t0 + Duration::from_secs(s), online)))
            .filter(|(_, s)| *s != Step::Wait)
            .collect()
    }

    #[test]
    fn sleeps_a_minute_after_the_wifi_is_back() {
        let t0 = Instant::now();
        let mut r = Run::new(t0);
        // The night of 2026-12-14: no Wi-Fi for 10 minutes.
        let off = ticks(&mut r, t0, 0, 660, false);
        assert_eq!(off.len(), 11);
        assert!(off.iter().all(|(s, step)| *step == Step::Scan && s % 60 == 0));
        assert_eq!(ticks(&mut r, t0, 660, 730, true), [(720, Step::Sleep(Why::NoPc))]);
    }

    #[test]
    fn gives_up_without_wifi() {
        let t0 = Instant::now();
        let mut r = Run::new(t0);
        assert!(ticks(&mut r, t0, 0, 1800, false).iter().all(|(_, s)| *s == Step::Scan));
        // The sleep doesn't begin: asked for again.
        assert_eq!(ticks(&mut r, t0, 1800, 1870, false), [(1800, Step::Sleep(Why::NoWifi)), (1860, Step::Sleep(Why::NoWifi))]);
    }

    #[test]
    fn a_break_starts_the_minute_again() {
        let t0 = Instant::now();
        let mut r = Run::new(t0);
        // Right after a resume NetworkManager still says connected, then joins again.
        assert_eq!(ticks(&mut r, t0, 0, 2, true), []);
        assert_eq!(ticks(&mut r, t0, 2, 6, false), [(2, Step::Scan)]);
        assert_eq!(ticks(&mut r, t0, 6, 70, true), [(66, Step::Sleep(Why::NoPc))]);
    }

    #[test]
    fn wifi_back_late_still_gets_its_minute() {
        let t0 = Instant::now();
        let mut r = Run::new(t0);
        ticks(&mut r, t0, 0, 1790, false);
        assert_eq!(ticks(&mut r, t0, 1790, 1851, true), [(1850, Step::Sleep(Why::NoPc))]);
    }
}
