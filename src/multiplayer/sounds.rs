//! What a guest hears of the world (`PROTOCOL.md`, Playing). Their own game makes the
//! sounds of what it moves or shows by itself: steps, and what the player at it digs and
//! opens. The host tells of all others near them.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use super::host::Host;
use crate::creatures::events::CreatureDid;
use crate::player::events::{PlayerDid, PlayerEvent};
use crate::player::local::LocalPlayer;
use crate::player::movement::Body;
use crate::protocol::{self, Point, ServerMessage, Text};
use crate::sound::play::{BlockEvent, BlockSound, Sound, ToldSound, UseSoundAt};

/// The most sounds a guest's game listens to in a frame.
pub(super) const A_FRAME: usize = 16;

/// All that is heard in the world of the host.
#[derive(SystemParam)]
pub(super) struct Heard<'w, 's> {
    blocks: MessageReader<'w, 's, BlockSound>,
    uses: MessageReader<'w, 's, UseSoundAt>,
    creatures: MessageReader<'w, 's, CreatureDid>,
    players: MessageReader<'w, 's, PlayerDid>,
}

fn mouth(body: &Body) -> Vec3 {
    body.feet + Vec3::Y * body.eye_height()
}

/// Tells each guest what they hear that their own game does not know of.
pub(super) fn tell(mut host: ResMut<Host>, mut heard: Heard, bodies: Query<&Body>) {
    let feet = |event| matches!(event, BlockEvent::Step | BlockEvent::Land);
    let blocks = heard.blocks.read().filter(|it| !feet(it.event));
    let blocks = blocks.map(|it| (Sound::Block(it.material, it.event), it.by, it.at));
    let uses = heard.uses.read();
    let uses = uses.map(|it| (Sound::Use(it.sound), it.by, it.at));
    let creatures = heard.creatures.read();
    let creatures = creatures.map(|it| (Sound::Creature(it.kind, it.event), None, it.at));
    let mut there: Vec<_> = blocks.chain(uses).chain(creatures).collect();
    let players: Vec<PlayerDid> = heard.players.read().copied().collect();
    there.extend(players.iter().filter_map(|did| {
        let at = mouth(bodies.get(did.player).ok()?);
        let heard = did.event.is_heard_by_others();
        heard.then_some((Sound::Player(did.event), Some(did.player), at))
    }));
    for guest in &mut host.guests {
        let Some(own) = guest.entity() else { continue };
        let Ok(body) = bodies.get(own) else { continue };
        let hears = |sound: Sound, at: Vec3| sound.gain_at(mouth(body).distance(at)) > 0.0;
        let around = there.iter();
        let around = around.filter(|(sound, by, at)| *by != Some(own) && hears(*sound, *at));
        let around = around.filter_map(|(sound, _, at)| Some((*sound, Some(Point::new(*at)?))));
        // Their game sees by itself when their eyes go under water.
        let at_eyes = |event| matches!(event, PlayerEvent::EyesUnder | PlayerEvent::EyesOut);
        let theirs = (players.iter()).filter(|did| did.player == own && !at_eyes(did.event));
        let theirs = theirs.map(|did| (Sound::Player(did.event), None));
        for (sound, place) in around.chain(theirs) {
            if let Some(name) = Text::new(&sound.group()) {
                let sound = protocol::Sound { name, place };
                guest.link.send(&ServerMessage::Sound(sound));
            }
        }
    }
}

/// The player at this computer hears what the host tells of. A sound their game does not
/// have is silent.
pub(super) fn hear(commands: &mut Commands, told: &protocol::Sound) {
    let sound = Sound::of_group(told.name.as_str());
    match (sound, told.place) {
        (Some(sound), Some(at)) => {
            commands.write_message(ToldSound {
                sound,
                at: at.get(),
            });
        }
        (Some(Sound::Player(event)), None) => commands.run_system_cached_with(own_did, event),
        _ => {}
    }
}

/// The player at this computer did `event`, as the host tells.
fn own_did(
    In(event): In<PlayerEvent>,
    own: Option<Single<Entity, With<LocalPlayer>>>,
    mut did: MessageWriter<PlayerDid>,
) {
    did.write_batch(own.map(|player| PlayerDid {
        player: *player,
        event,
    }));
}
