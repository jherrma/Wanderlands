//! How a guest moves in the world of another (`PROTOCOL.md`, Playing). Their game
//! moves them at once, by the rules the server moves them by. When the server says
//! where they really are, the game compares it with where it had them then; if the
//! two differ, it starts from there and moves them by all that came after.

use std::collections::VecDeque;

use bevy::log::error;

use super::forms;
use crate::modes::GameMode;
use crate::player::Moves;
use crate::player::ground::Ground;
use crate::player::hunger::PlayerHunger;
use crate::player::movement::Body;
use crate::protocol::{self, Input, List, OwnBody};

/// The most ticks kept for the server to answer: those of 5 seconds.
const MOST_TICKS: usize = 100;

/// One tick the game has moved the player by.
#[derive(Debug)]
struct Step {
    tick: u64,
    moves: protocol::Moves,
    /// Where it led.
    body: Body,
}

#[derive(Debug, Default)]
pub(super) struct Walk {
    /// The number of the last tick.
    pub tick: u64,
    /// The ticks the server has not answered, and the last that it has.
    steps: VecDeque<Step>,
    /// The newest answer of the server, until it is looked at.
    answer: Option<OwnBody>,
    answered: u64,
}

impl Walk {
    pub fn hear(&mut self, answer: OwnBody) {
        // One that was overtaken says nothing new.
        if answer.last_input >= self.answered {
            self.answered = answer.last_input;
            self.answer = Some(answer);
        }
    }

    /// Moves `body` by the next tick, as the player in `mode` with this `hunger`
    /// `wants` to. Gives what to send of it.
    pub fn step<G: Ground>(
        &mut self,
        body: &mut Body,
        wants: &Moves,
        mode: GameMode,
        hunger: Option<&PlayerHunger>,
        world: &G,
    ) -> Option<Input> {
        if let Some(answer) = self.answer.take() {
            self.put_right(body, &answer, mode, hunger, world);
        }
        // The game moves the player by what the server gets, to the last bit.
        let Some(now) = forms::sent_moves(wants) else {
            error!("no message can say how the player moves");
            return None;
        };
        forms::moves(&now).step(body, mode, hunger, world);
        self.tick = self.tick.saturating_add(1);
        let before = self.steps.iter().rev().map(|step| step.moves.clone());
        let before = List::new(before.take(7).collect()).unwrap_or_default();
        self.steps.push_back(Step {
            tick: self.tick,
            moves: now.clone(),
            body: *body,
        });
        if self.steps.len() > MOST_TICKS {
            self.steps.pop_front();
        }
        let tick = self.tick;
        Some(Input { tick, now, before })
    }

    fn put_right<G: Ground>(
        &mut self,
        body: &mut Body,
        answer: &OwnBody,
        mode: GameMode,
        hunger: Option<&PlayerHunger>,
        world: &G,
    ) {
        self.steps.retain(|step| step.tick >= answer.last_input);
        let is = forms::body(&answer.body);
        let mut later = self.steps.iter_mut().peekable();
        if let Some(step) = later.next_if(|step| step.tick == answer.last_input) {
            if step.body == is {
                return;
            }
            step.body = is;
        }
        *body = is;
        for step in later {
            forms::moves(&step.moves).step(body, mode, hunger, world);
            step.body = *body;
        }
    }
}
