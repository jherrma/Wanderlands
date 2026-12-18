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
    /// Each waiting place, with the ticks left until it updates, for a save
    /// (`specification/FLUIDS.md`, Water and the world: what is still
    /// spreading goes on after loading).
    pub(super) fn waiting(&self) -> Vec<(IVec3, u32)> {
        self.due
            .iter()
            .map(|(&pos, &at)| {
                let left = at.saturating_sub(self.now);
                (IVec3::from(pos), u32::try_from(left).unwrap_or(u32::MAX))
            })
            .collect()
    }

    /// A schedule that goes on where a save left it: each place updates
    /// once its ticks left are over.
    pub(super) fn resume(waiting: &[(IVec3, u32)]) -> Self {
        Self {
            now: 0,
            due: waiting
                .iter()
                .map(|&(pos, left)| (pos.into(), u64::from(left)))
                .collect(),
        }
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

    /// Takes the places due this tick out of the schedule, in a fixed order.
    pub(super) fn take_due(&mut self) -> Vec<IVec3> {
        let now = self.now;
        let due: Vec<(i32, i32, i32)> = self
            .due
            .iter()
            .filter(|&(_, &at)| at <= now)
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
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    const HERE: IVec3 = IVec3::new(1, 2, 3);

    #[test]
    fn a_woken_place_is_due_one_pace_later() {
        let mut schedule = Schedule::default();
        schedule.wake(HERE, 3);
        for _ in 0..2 {
            schedule.advance();
            assert!(schedule.take_due().is_empty(), "not yet due");
        }
        schedule.advance();
        assert_eq!(schedule.take_due(), vec![HERE]);
        assert!(schedule.take_due().is_empty(), "taken once");
    }

    #[test]
    fn waking_again_keeps_the_earlier_tick() {
        let mut schedule = Schedule::default();
        schedule.wake(HERE, 2);
        schedule.wake(HERE, 9);
        schedule.advance();
        schedule.advance();
        assert_eq!(schedule.take_due(), vec![HERE]);
    }

    #[test]
    fn a_resumed_schedule_waits_the_ticks_that_were_left() {
        let mut schedule = Schedule::default();
        schedule.wake(HERE, 5);
        schedule.advance();
        let waiting = schedule.waiting();
        assert_eq!(waiting, vec![(HERE, 4)]);
        let mut resumed = Schedule::resume(&waiting);
        for _ in 0..3 {
            resumed.advance();
        }
        assert!(resumed.take_due().is_empty());
        resumed.advance();
        assert_eq!(resumed.take_due(), vec![HERE]);
    }

    #[test]
    fn near_holds_each_changed_place_and_its_six_neighbours_once() {
        let places: Vec<IVec3> = near(&[HERE, HERE + IVec3::X]).collect();
        assert_eq!(places.len(), 12, "two places beside each other share two");
        assert!(places.contains(&HERE) && places.contains(&(HERE + IVec3::NEG_Y)));
    }
}
