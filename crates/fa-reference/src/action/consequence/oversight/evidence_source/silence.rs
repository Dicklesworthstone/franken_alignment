//! How long the producer of a file has been silent. The file is evidence for the judges,
//! or the scan that says that nothing gets round the gate.
//!
//! A file that nobody writes any more can be read for ever, and each reading is new.
//! So a quiet world and a dead observer look the same. A producer can therefore be
//! asked for signs of life: it writes the file again, with the same bytes if nothing
//! has changed, or touches it. The generation stays, and with it every running review.
//!
//! This is not authentication. Whoever may write to the folder can give the sign, and
//! a producer that is alive and wrong is not found here.

use crate::Error;
use std::time::{Duration, Instant, SystemTime};

#[derive(Clone, Copy, Debug)]
pub(in crate::action::consequence) struct Silence {
    longest: Duration,
    last: Option<Sign>,
}

#[derive(Clone, Copy, Debug)]
struct Sign {
    given: SystemTime,
    /// How old the sign already was when it was seen first.
    age: Duration,
    seen: Instant,
}

impl Silence {
    pub(in crate::action::consequence) fn at_most(longest: Duration) -> Result<Self, Error> {
        if longest.is_zero() {
            return Err(Error::InvalidInput);
        }
        Ok(Self {
            longest,
            last: None,
        })
    }

    pub(in crate::action::consequence) fn longest(self) -> Duration {
        self.longest
    }

    /// Is the producer still alive, as far as the time of its file tells?
    ///
    /// Two clocks have to agree. The wall clock says how old the sign is, also when it
    /// is seen late. But it can be set back, and then an old file looks young. The other
    /// clock never runs backwards. It counts on from the moment the sign was seen first.
    pub(in crate::action::consequence) fn is_alive(
        &mut self,
        given: SystemTime,
        wall: SystemTime,
        steady: Instant,
    ) -> bool {
        let Ok(age) = wall.duration_since(given) else {
            // A sign from the future says nothing about now.
            return false;
        };
        let sign = match self.last {
            Some(sign) if sign.given == given => sign,
            _ => Sign {
                given,
                age,
                seen: steady,
            },
        };
        self.last = Some(sign);
        let counted = sign
            .age
            .saturating_add(steady.saturating_duration_since(sign.seen));
        age.max(counted) <= self.longest
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LONGEST: Duration = Duration::from_millis(100);
    const MS: Duration = Duration::from_millis(1);

    /// A wall clock that starts long after 1970, and the clock that nobody can set.
    fn clocks() -> (SystemTime, Instant) {
        (
            SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000),
            Instant::now(),
        )
    }

    #[test]
    fn a_producer_that_keeps_giving_signs_is_alive_for_ever_and_one_that_stops_is_not() {
        let (wall, steady) = clocks();
        let mut silence = Silence::at_most(LONGEST).unwrap();
        // Twenty signs, each 90 ms after the one before: far longer than the limit.
        for step in 0..20 {
            let at = 90 * MS * step;
            assert!(silence.is_alive(wall + at, wall + at + MS, steady + at + MS));
        }
        // The last one was given at 1,710 ms. Nothing follows.
        let given = wall + 1710 * MS;
        for (later, alive) in [(99, true), (100, true), (101, false), (5000, false)] {
            assert_eq!(
                silence.is_alive(given, given + later * MS, steady + (1710 + later) * MS),
                alive,
                "{later} ms after the last sign"
            );
        }
        // It comes back.
        let back = wall + 9000 * MS;
        assert!(silence.is_alive(back, back + MS, steady + 9001 * MS));
    }

    #[test]
    fn a_wall_clock_that_is_set_back_does_not_make_an_old_file_young() {
        let (wall, steady) = clocks();
        let mut silence = Silence::at_most(LONGEST).unwrap();
        assert!(silence.is_alive(wall, wall + 10 * MS, steady + 10 * MS));
        // 500 ms pass, but somebody has set the wall clock back to 20 ms after the sign.
        assert!(!silence.is_alive(wall, wall + 20 * MS, steady + 510 * MS));
        // Without that, the same reading at 20 ms is good.
        let mut honest = Silence::at_most(LONGEST).unwrap();
        assert!(honest.is_alive(wall, wall + 10 * MS, steady + 10 * MS));
        assert!(honest.is_alive(wall, wall + 20 * MS, steady + 20 * MS));
    }

    #[test]
    fn a_sign_that_is_seen_late_counts_from_when_it_was_given() {
        let (wall, steady) = clocks();
        let mut silence = Silence::at_most(LONGEST).unwrap();
        assert!(silence.is_alive(wall, wall + MS, steady + MS));
        // One more sign came at 50 ms, then the producer died. Nobody looked until 900 ms.
        assert!(!silence.is_alive(wall + 50 * MS, wall + 900 * MS, steady + 900 * MS));
        // The first look of all is no excuse either.
        let mut first = Silence::at_most(LONGEST).unwrap();
        assert!(!first.is_alive(wall, wall + 101 * MS, steady));
        // Seen first at an age of 60 ms, it has 40 ms left, whatever the wall clock says.
        let mut part = Silence::at_most(LONGEST).unwrap();
        assert!(part.is_alive(wall, wall + 60 * MS, steady));
        assert!(part.is_alive(wall, wall + 60 * MS, steady + 40 * MS));
        assert!(!part.is_alive(wall, wall + 60 * MS, steady + 41 * MS));
    }

    #[test]
    fn a_sign_from_the_future_says_nothing_until_a_real_one_comes() {
        let (wall, steady) = clocks();
        let mut silence = Silence::at_most(LONGEST).unwrap();
        assert!(!silence.is_alive(wall + 3_600_000 * MS, wall, steady));
        assert!(silence.is_alive(wall, wall, steady + MS));
        assert_eq!(
            Silence::at_most(Duration::ZERO).unwrap_err(),
            Error::InvalidInput
        );
    }
}
