use std::collections::HashMap;
use std::time::{Duration, Instant};

const LATE_ANSWERS: u32 = 5;
/// An impatient person clicks a frozen app many times: that is one failure, not many.
const COUNTED_EVERY: Duration = Duration::from_secs(2);

/// How many clicks in a row an app has left without an answer.
#[derive(Default)]
pub struct Patience(HashMap<String, (u32, Instant)>);

impl Patience {
    pub fn is_out(&self, app: &str) -> bool {
        self.0
            .get(app)
            .is_some_and(|(late, _)| *late >= LATE_ANSWERS)
    }

    pub fn answered(&mut self, app: &str) {
        self.0.remove(app);
    }

    /// Whether this was the one that ran it out.
    pub fn late(&mut self, app: &str, now: Instant) -> bool {
        let Some((late, last)) = self.0.get_mut(app) else {
            self.0.insert(app.to_owned(), (1, now));
            return false;
        };
        if *late >= LATE_ANSWERS || now.duration_since(*last) < COUNTED_EVERY {
            return false;
        }
        *late += 1;
        *last = now;
        *late == LATE_ANSWERS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn runs_out(patience: &mut Patience, app: &str, start: Instant) -> Option<u32> {
        (1..=LATE_ANSWERS * 2).find(|nth| patience.late(app, start + COUNTED_EVERY * *nth))
    }

    #[test]
    fn enough_late_answers_in_a_row_run_it_out_and_it_is_told_once() {
        let mut patience = Patience::default();
        let start = Instant::now();
        assert!(!patience.is_out("chat"));
        assert_eq!(runs_out(&mut patience, "chat", start), Some(LATE_ANSWERS));
        assert!(patience.is_out("chat"));
        assert!(!patience.is_out("notes"), "one app does not cost another");
        assert_eq!(runs_out(&mut patience, "chat", start), None);
    }

    #[test]
    fn one_answer_in_time_starts_the_count_again() {
        let mut patience = Patience::default();
        let start = Instant::now();
        for nth in 1..LATE_ANSWERS {
            assert!(!patience.late("chat", start + COUNTED_EVERY * nth));
        }
        patience.answered("chat");
        assert_eq!(runs_out(&mut patience, "chat", start), Some(LATE_ANSWERS));
    }

    #[test]
    fn hammering_a_frozen_app_counts_as_one() {
        let mut patience = Patience::default();
        let start = Instant::now();
        for nth in 0..50 {
            assert!(!patience.late("chat", start + Duration::from_millis(20 * nth)));
        }
        assert!(!patience.is_out("chat"));
    }
}
