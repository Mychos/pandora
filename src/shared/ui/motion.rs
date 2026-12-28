//! Only animate presentation. The underlying action and focus change immediately.
use gpui::{Animation, SpringAnimation, SpringConfig};
use std::time::Duration;

pub(crate) fn selection(active: bool) -> SpringAnimation<f32> {
    SpringAnimation::new(SpringConfig::new(740.0, 38.0, 1.0))
        .to(if active { 1.0 } else { 0.0 })
        .with_epsilon(0.01)
}

pub(crate) fn enter(ms: u64) -> Animation {
    Animation::new(Duration::from_millis(ms)).with_easing(|t| 1.0 - (1.0 - t).powi(3))
}

// Ease out past the target, then settle. Keep the final frame exact for reduced motion.
pub(crate) fn pop(t: f32) -> f32 {
    let x = t - 1.0;
    1.0 + x * x * (3.4 * x + 2.4)
}

#[cfg(test)]
mod tests {
    #[test]
    fn pop_settles_after_a_small_overshoot() {
        assert_eq!(super::pop(0.0), 0.0);
        assert_eq!(super::pop(1.0), 1.0);
        let peak = (0..=100)
            .map(|i| super::pop(i as f32 / 100.0))
            .fold(0.0, f32::max);
        assert!((1.1..1.2).contains(&peak));
    }
}
