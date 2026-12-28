use std::time::{Duration, Instant};

/// How long the curtain outlives the focus coming back. Longer than any
/// compositor takes to hand over the click that asked for it.
const HOLD: Duration = Duration::from_millis(60);

/// How long a native move that never lost focus keeps the curtain away.
const MOVE_GRACE: Duration = Duration::from_secs(1);

/// A move that never reports focus back cannot suppress the curtain forever.
const MOVE_MAX: Duration = Duration::from_secs(30);

pub struct Frame {
    pub covering: bool,
    pub wake: Option<Duration>,
}

#[derive(Default)]
pub struct Curtain {
    seen_active: bool,
    cover_shown: bool,
    cover_focused: bool,
    cover_lift: Option<Instant>,
    moving: bool,
    moving_lost: bool,
    moving_since: Option<Instant>,
}

impl Curtain {
    pub fn seen_active(&self) -> bool {
        self.seen_active
    }

    pub fn moving(&self) -> bool {
        self.moving
    }

    pub fn moved(&mut self, now: Instant) {
        self.moving = true;
        self.moving_lost = false;
        self.moving_since = Some(now);
    }

    fn settle(&mut self, focused: bool, released: bool, now: Instant) {
        if !self.moving {
            return;
        }
        if !focused {
            self.moving_lost = true;
        }
        let age = self
            .moving_since
            .map_or(Duration::MAX, |at| now.saturating_duration_since(at));
        if released
            || (focused && self.moving_lost)
            || (!self.moving_lost && age >= MOVE_GRACE)
            || age >= MOVE_MAX
        {
            self.moving = false;
            self.moving_lost = false;
            self.moving_since = None;
        }
    }

    pub fn frame(
        &mut self,
        focused: bool,
        hide_unfocused: bool,
        now: Instant,
        released: bool,
    ) -> Frame {
        self.settle(focused, released, now);
        if focused {
            self.seen_active = true;
        }
        let moving = self.moving;
        let waiting = self.cover_lift.is_some_and(|at| at > now);
        let mut hold_started = false;
        if self.seen_active
            && focused
            && !self.cover_focused
            && self.cover_shown
            && !waiting
            && !moving
        {
            self.cover_lift = Some(now + HOLD);
            hold_started = true;
        }
        self.cover_focused = focused;
        let holding = self.cover_lift.is_some_and(|at| at > now);
        if focused && !holding {
            self.cover_lift = None;
        }
        let covering = self.seen_active && hide_unfocused && !moving && (!focused || holding);
        self.cover_shown = covering;

        let mut wake = if hold_started {
            Some(HOLD)
        } else if holding {
            self.cover_lift.map(|at| at.saturating_duration_since(now))
        } else {
            None
        };
        if self.moving {
            let age = self
                .moving_since
                .map_or(Duration::MAX, |at| now.saturating_duration_since(at));
            let deadline = if self.moving_lost || age >= MOVE_GRACE {
                MOVE_MAX
            } else {
                MOVE_GRACE
            };
            let remaining = deadline.saturating_sub(age);
            wake = Some(wake.map_or(remaining, |wait| wait.min(remaining)));
        }
        Frame { covering, wake }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_native_move_is_not_background() {
        let now = Instant::now();
        let mut curtain = Curtain::default();
        curtain.moved(now);
        curtain.settle(true, false, now);
        assert!(
            curtain.moving(),
            "the frame after StartDrag can still read as focused"
        );
        curtain.settle(false, false, now);
        assert!(curtain.moving(), "the gesture outlasts the lost focus");
        curtain.settle(true, false, now);
        assert!(!curtain.moving(), "focus back ends the gesture");

        curtain.moved(now);
        curtain.settle(true, true, now);
        assert!(
            !curtain.moving(),
            "a release ends it even without a focus event"
        );
    }

    #[test]
    fn a_move_that_never_lost_focus_does_not_pin_the_curtain_away() {
        let now = Instant::now();
        let mut curtain = Curtain::default();
        curtain.moved(now);
        curtain.settle(true, false, now + MOVE_GRACE);
        assert!(
            !curtain.moving(),
            "the grace is over, so the window behaves normally"
        );
    }

    #[test]
    fn the_click_that_brings_the_focus_back_finds_the_curtain() {
        let now = Instant::now();
        let mut curtain = Curtain::default();
        assert!(!curtain.frame(true, true, now, false).covering);
        assert!(curtain.frame(false, true, now, false).covering);

        let back = now + Duration::from_millis(10);
        let returned = curtain.frame(true, true, back, false);
        assert!(returned.covering);
        assert!(
            curtain
                .frame(true, true, back + Duration::from_millis(30), false)
                .covering
        );
        assert!(
            !curtain
                .frame(true, true, back + HOLD + Duration::from_millis(1), false)
                .covering
        );
    }

    #[test]
    fn a_native_move_keeps_the_curtain_away() {
        let now = Instant::now();
        let mut curtain = Curtain::default();
        assert!(!curtain.frame(true, true, now, false).covering);
        curtain.moved(now);
        assert!(!curtain.frame(false, true, now, false).covering);
        curtain.settle(true, false, now + MOVE_GRACE);
        assert!(!curtain.frame(true, true, now + MOVE_GRACE, false).covering);
    }
}
