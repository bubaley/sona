use std::time::{Duration, Instant};

const HOLD: Duration = Duration::from_millis(350);

#[derive(Default)]
pub struct Gesture {
    down: Option<(Instant, Option<u64>)>,
}

impl Gesture {
    /// Start immediately. Only the release of a long press which actually
    /// started a recording can stop it. A tap or a stop press has no key-up action.
    pub fn update(
        &mut self,
        pressed: bool,
        now: Instant,
        toggle: impl FnOnce() -> Option<u64>,
    ) -> Option<u64> {
        if pressed {
            self.down.get_or_insert_with(|| (now, toggle()));
            return None;
        }
        let (start, session) = self.down.take()?;
        if now.duration_since(start) >= HOLD {
            session
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tap_latches_and_second_press_only_stops() {
        let t = Instant::now();
        let mut g = Gesture::default();
        assert_eq!(g.update(true, t, || Some(3)), None);
        assert_eq!(
            g.update(false, t + Duration::from_millis(349), || unreachable!()),
            None
        );
        assert_eq!(g.update(true, t + Duration::from_secs(2), || None), None);
        assert_eq!(
            g.update(false, t + Duration::from_secs(4), || unreachable!()),
            None
        );
    }
    #[test]
    fn long_press_releases_original_session_exactly_once() {
        let t = Instant::now();
        let mut g = Gesture::default();
        assert_eq!(g.update(true, t, || Some(5)), None);
        assert_eq!(
            g.update(true, t + Duration::from_millis(240), || unreachable!()),
            None
        );
        assert_eq!(g.update(false, t + HOLD, || unreachable!()), Some(5));
        assert_eq!(g.update(false, t + HOLD, || unreachable!()), None);
    }
}
