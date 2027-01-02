//! A server saves its world at an interval, when it is asked to and when it stops
//! (`specification/SERVER.md`).

use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};

use crate::app_state::SharedWorld;
use crate::save::{SaveWorldError, Saved, WorldSaver};

type Written = Result<Saved, SaveWorldError>;

/// When the world is saved.
#[derive(Resource)]
pub(super) struct Saving {
    interval: Timer,
    /// Whether anybody was there since the last save. Without them the world stood still.
    changed: bool,
    /// Whether to save as soon as no other save is being written.
    pub due: bool,
    running: Option<Task<Written>>,
}

impl Saving {
    pub fn new(interval: std::time::Duration, due: bool) -> Self {
        Self {
            interval: Timer::new(interval, TimerMode::Repeating),
            changed: false,
            due,
            running: None,
        }
    }

    fn tell(&mut self, written: Written) -> bool {
        match &written {
            Ok(_) => info!("the world is saved"),
            Err(error) => {
                error!("the world is not saved: {error}");
                self.changed = true;
            }
        }
        written.is_ok()
    }
}

pub(super) fn save(
    mut saving: ResMut<Saving>,
    mut saver: WorldSaver,
    time: Res<Time<Real>>,
    shared: Res<SharedWorld>,
) {
    saving.changed |= *shared != SharedWorld::Empty;
    saving.due |= saving.interval.tick(time.delta()).just_finished() && saving.changed;
    if let Some(running) = &mut saving.running {
        let Some(written) = block_on(poll_once(running)) else {
            return;
        };
        saving.running = None;
        saving.tell(written);
    }
    if std::mem::take(&mut saving.due) {
        saving.changed = false;
        // The world goes on while it is written.
        match saver.snapshot() {
            Ok(job) => {
                let write = async move { job.write() };
                saving.running = Some(AsyncComputeTaskPool::get().spawn(write));
            }
            Err(error) => _ = saving.tell(Err(error)),
        }
    }
}

/// The last save, once an earlier one is written.
pub(super) fn save_at_the_end(
    mut saving: ResMut<Saving>,
    mut saver: WorldSaver,
    mut exit: MessageWriter<AppExit>,
) {
    if let Some(running) = saving.running.take() {
        _ = block_on(running);
    }
    if !saving.tell(saver.save()) {
        exit.write(AppExit::error());
    }
}
