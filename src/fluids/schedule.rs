//! When each fluid place updates next: the schedule water and lava share.
//! A place that changes wakes the fluid at it and next to it, which then
//! updates one pace of its fluid later.

use std::collections::{BTreeMap, BTreeSet};

use bevy::math::IVec3;

use super::NEIGHBOURS;

/// The fluid places that wait to update, and the game tick each waits for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Schedule {
    /// The ticks counted so far.
    now: u64,
    /// Each place that is due to update, with the tick it is due at.
    due: BTreeMap<(i32, i32, i32), u64>,
}

impl Schedule {
    /// Takes the waiting places that `wanted` accepts out of the schedule,
    /// each with the ticks left until it updates, for a save or a part of
    /// the world that is unloaded (`specification/FLUIDS.md`, Water and the
    /// world). [`Schedule::wake`] with those ticks lets a place go on.
    pub(super) fn take_waiting(&mut self, wanted: impl Fn(IVec3) -> bool) -> Vec<(IVec3, u32)> {
        let mut taken = Vec::new();
        let now = self.now;
        self.due.retain(|&pos, &mut at| {
            let pos = IVec3::from(pos);
            let take = wanted(pos);
            if take {
                let left = at.saturating_sub(now);
                taken.push((pos, u32::try_from(left).unwrap_or(u32::MAX)));
            }
            !take
        });
        taken
    }

    /// The ticks counted so far.
    pub(super) fn now(&self) -> u64 {
        self.now
    }

    /// Counts one more game tick.
    pub(super) fn advance(&mut self) {
        self.now += 1;
    }

    /// Wakes the place `pos`: it updates `pace` ticks from now, or earlier
    /// if it already waits for an earlier tick.
    pub(super) fn wake(&mut self, pos: IVec3, pace: u32) {
        let at = self.now + u64::from(pace);
        self.due
            .entry(pos.into())
            .and_modify(|due| *due = (*due).min(at))
            .or_insert(at);
    }

    /// Takes the places due this tick that are `ready` out of the schedule,
    /// in a fixed order. The others stay due.
    pub(super) fn take_due(&mut self, ready: impl Fn(IVec3) -> bool) -> Vec<IVec3> {
        let now = self.now;
        let due: Vec<(i32, i32, i32)> = self
            .due
            .iter()
            .filter(|&(&pos, &at)| at <= now && ready(pos.into()))
            .map(|(&pos, _)| pos)
            .collect();
        for pos in &due {
            self.due.remove(pos);
        }
        due.into_iter().map(IVec3::from).collect()
    }
}

/// The places in `changes` and the places next to them, each once, in a
/// fixed order: where a fluid may have to react to a change.
pub(super) fn near(changes: &[IVec3]) -> impl Iterator<Item = IVec3> {
    let mut near = BTreeSet::new();
    for &pos in changes {
        near.insert(<(i32, i32, i32)>::from(pos));
        for offset in NEIGHBOURS {
            near.insert((pos + offset).into());
        }
    }
    near.into_iter().map(IVec3::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HERE: IVec3 = IVec3::new(1, 2, 3);

    #[test]
    fn a_woken_place_is_due_one_pace_later() {
        let mut schedule = Schedule::default();
        schedule.wake(HERE, 3);
        for _ in 0..2 {
            schedule.advance();
            assert!(schedule.take_due(|_| true).is_empty(), "not yet due");
        }
        schedule.advance();
        assert_eq!(schedule.take_due(|_| true), vec![HERE]);
        assert!(schedule.take_due(|_| true).is_empty(), "taken once");
    }

    #[test]
    fn a_resumed_schedule_waits_the_ticks_that_were_left() {
        let mut schedule = Schedule::default();
        schedule.wake(HERE, 5);
        schedule.advance();
        let waiting = schedule.take_waiting(|_| true);
        assert_eq!(waiting, vec![(HERE, 4)]);
        let mut resumed = Schedule::default();
        resumed.wake(HERE, 4);
        for _ in 0..3 {
            resumed.advance();
        }
        assert!(resumed.take_due(|_| true).is_empty());
        resumed.advance();
        assert_eq!(resumed.take_due(|_| true), vec![HERE]);
    }
}
