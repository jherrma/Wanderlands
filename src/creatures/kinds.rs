//! What a creature kind is (`specification/MOBS.md`, The MVP creatures;
//! `game-mechanics/CREATURES.md`): its health, sizes, home, speeds, attacks,
//! drops, sounds and looks. The kinds are defined by scripts, those of the base
//! game in `data/scripts/core/creatures.lua`. What a creature does follows from
//! what its kind says, never from which kind it is.

use super::arrows::Flight;
use super::gait::Gait;
use super::idle::Habit;
use crate::difficulty::Difficulty;
use crate::scripting::content::active;
use crate::tick::TICKS_PER_SECOND;
use crate::worldgen::Biome;

/// How a creature kind stands to the player (`specification/MOBS.md`, Kinds
/// of creature).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nature {
    Friendly,
    Neutral,
    Hostile,
    /// A bird of the trees (`specification/BIRDS.md`), which no limit of the
    /// others counts.
    Bird,
}

/// The box in which the crosshair points at a creature and a blow hits it
/// (`game-mechanics/CREATURES.md`, Creatures: hit boxes), in blocks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    pub width: f32,
    /// From its front to its back.
    pub length: f32,
    pub height: f32,
}

/// The sizes and the look of a creature, grown or young.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Form {
    /// The room it takes as it moves and stands, the same in both directions
    /// across the ground, in blocks (`game-mechanics/CREATURES.md`,
    /// Creatures: sizes).
    pub width: f32,
    pub height: f32,
    pub hit: Hit,
    /// The logical name of its model, for the asset lookup.
    pub model: &'static str,
}

/// How a hostile kind hunts the player (`game-mechanics/CREATURES.md`, Hostile
/// creatures: speeds and sight).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hunter {
    /// How fast it hunts, in blocks per second.
    pub speed: f32,
    /// Its greatest view distance, in blocks.
    pub sees: f32,
    /// How fast it climbs walls, in blocks per second; `None` for a kind that
    /// does not.
    pub climbs: Option<f32>,
}

/// The health points an attack takes on peaceful, easy, medium and hard.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Damages(pub [f32; 4]);

impl Damages {
    /// Those on `difficulty`.
    pub fn on(self, difficulty: Difficulty) -> f32 {
        difficulty.of(self.0)
    }
}

/// How a kind strikes up close (`game-mechanics/CREATURES.md`, Hostile
/// creatures: damage, Friendly creatures and wolves, Wolves).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Strike {
    pub damages: Damages,
    /// The ticks from the start of one strike to the start of the next.
    pub every: u32,
}

/// How a kind shoots with a bow (`game-mechanics/CREATURES.md`, The archer's
/// shot, Arrows).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shooter {
    pub damages: Damages,
    /// The ticks it draws before the arrow leaves.
    pub draws: u32,
    /// The ticks from the start of one draw to the start of the next.
    pub every: u32,
    pub flight: Flight,
    /// How high above its feet the arrow leaves, in blocks.
    pub height: f32,
}

/// How a kind blows itself up (`game-mechanics/CREATURES.md`, The cackler's
/// blast). Distances are in blocks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Blaster {
    /// A player this near whom it sees makes it laugh.
    pub near: f32,
    /// With no player this near it calms down.
    pub far: f32,
    /// The ticks it laughs before the blast.
    pub laughs: u32,
    /// How far from its centre the blast destroys blocks.
    pub destroys: i32,
    /// How far from its centre the blocks leave no items, corners included.
    pub leaves_nothing: i32,
    /// How far from its centre the blast hurts and pushes.
    pub reach: f32,
    /// How far it pushes at its centre.
    pub push: f32,
    /// What it takes at its centre.
    pub damages: Damages,
}

/// How a neutral kind fights whoever attacks it or, once tamed, its player
/// (`game-mechanics/CREATURES.md`, Friendly creatures and wolves, Wolves).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Defender {
    /// How fast it goes for its foe, in blocks per second.
    pub speed: f32,
    /// A wild one calms down when the player is farther away than this, in
    /// blocks, and a tamed one gives up on a creature farther than this from
    /// its player.
    pub lets_go: f32,
    /// The ticks after it was last hurt after which a wild one calms down.
    pub angry: u32,
    /// The ticks after which a tamed one gives up on a creature it has not
    /// reached.
    pub unreached: u32,
    /// The maximum health of a tamed one.
    pub tamed_health: f32,
}

/// One line of what a kind drops, rolled on its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Drop {
    pub item: &'static str,
    /// What it is instead when the creature died burning, for meat.
    pub cooked: Option<&'static str>,
    /// How likely it is, in percent.
    pub chance: u32,
    /// The least and the most of it, each count between them equally likely.
    pub count: (u32, u32),
}

/// The least and the most blocks the call of a kind may carry.
pub const CALL_REACH: (f32, f32) = (8.0, 128.0);

/// The sound a kind makes now and then (`game-mechanics/SOUND.md`;
/// `game-mechanics/BIRDS.md`, Calls).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Calls {
    /// It is heard once in this many ticks on average.
    pub every: u32,
    /// How loud it is, in dB below the loudest sound of play.
    pub loudness: f32,
    /// From how many blocks on it is silent; `None` where any other sound is.
    pub reach: Option<f32>,
}

/// How a kind of bird flies (`specification/BIRDS.md`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Flier {
    /// Its sizes and its look as it flies; those of a sitting one are its grown
    /// form.
    pub flying: Form,
    /// Whether it is about by night and not by day.
    pub by_night: bool,
}

/// One creature kind and its properties.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CreatureKind {
    /// The full id, `namespace:creature:descriptor` (`game-mechanics/BLOCKS.md`, Ids).
    pub id: &'static str,
    pub nature: Nature,
    /// Whether it is a creature of the water, which swims, and not of the
    /// land.
    pub swims: bool,
    /// The biomes it appears in, by daylight in a group (`specification/MOBS.md`,
    /// The MVP creatures); none for a hostile kind, which is tied to no place.
    pub home: &'static [Biome],
    /// Its health when it appears, its maximum, in points. The game spec
    /// gives one number for each kind, so a young one has it too.
    pub health: f32,
    pub grown: Form,
    /// Its young form; `None` for a kind with no young.
    pub young: Option<Form>,
    /// The least and the most creatures of a group that appears.
    pub group: (u32, u32),
    /// How it hunts the player; `None` for a kind that is not hostile.
    pub hunts: Option<Hunter>,
    /// How it flies; `None` for a kind that does not.
    pub flies: Option<Flier>,
    /// How it strikes up close; `None` for a kind that does not.
    pub strikes: Option<Strike>,
    /// How fast it wanders, in blocks per second; `None` for a kind that does
    /// not wander yet.
    pub wanders: Option<f32>,
    /// How far from its home it keeps as it wanders, in blocks
    /// (`game-mechanics/CREATURES.md`, Creatures: wandering); `None` for a kind
    /// with no area of its own.
    pub area: Option<f32>,
    /// How fast it flees when it is attacked, in blocks per second
    /// (`game-mechanics/CREATURES.md`, Friendly creatures and wolves, Moving);
    /// `None` for a kind that does not flee.
    pub flees: Option<f32>,
    /// How it shoots; `None` for a kind that does not.
    pub shoots: Option<Shooter>,
    /// How it blows itself up; `None` for a kind that does not.
    pub blasts: Option<Blaster>,
    /// Whether it leaps at its target, as `data/scripts/core/murkling.lua` says.
    pub leaps: bool,
    /// How it fights whoever attacks it; `None` for a neutral kind that does
    /// not, and for every other.
    pub defends: Option<Defender>,
    /// What a grown one leaves when it dies.
    pub drops: &'static [Drop],
    /// The sound it makes now and then; `None` for a silent kind.
    pub calls: Option<Calls>,
    /// It chitters once in this many ticks on average while it hunts; `None`
    /// for a kind that does not.
    pub chitters: Option<u32>,
    /// How the parts of its model move as it walks; `None` for one that moves
    /// all of a piece.
    pub gait: Option<Gait>,
    /// How it moves its head as it stands; `None` for one that holds it still.
    pub habit: Option<Habit>,
}

impl CreatureKind {
    /// Its form, `young` or grown; the grown one for a kind with no young.
    pub fn form(&self, young: bool) -> Form {
        self.young.filter(|_| young).unwrap_or(self.grown)
    }

    /// Whether it is a creature that fights up close or from a distance.
    pub fn fights(&self) -> bool {
        self.shoots.is_some() || self.strikes.is_some()
    }
}

/// A speed of `speed` blocks per second, in blocks per tick.
pub fn in_a_tick(speed: f32) -> f32 {
    speed / TICKS_PER_SECOND as f32
}

/// Every creature kind, those of the base game first, in the order the scripts
/// define them.
pub fn all() -> &'static [&'static CreatureKind] {
    active().creatures()
}

/// The creature kind with this full id, if the game knows it.
pub fn kind(id: &str) -> Option<&'static CreatureKind> {
    active().creature(id)
}

/// The kinds of the base game by name, for the tests.
#[cfg(test)]
macro_rules! named {
    ($($name:ident = $id:literal),* $(,)?) => {$(
        #[cfg(test)]
        pub static $name: std::sync::LazyLock<&'static CreatureKind> =
            std::sync::LazyLock::new(|| of_the_base_game(concat!("wanderlands:creature:", $id)));
    )*};
}

#[cfg(test)]
named! {
    COW = "cow", PIG = "pig", SHEEP = "sheep", CHICKEN = "chicken", HORSE = "horse",
    FISH = "fish", WOLF = "wolf", GLOOMER = "gloomer", MURKLING = "murkling", ARCHER = "archer",
    CACKLER = "cackler", SPARROW = "sparrow", ROBIN = "robin", BLACKBIRD = "blackbird",
    BLUE_TIT = "blue_tit", OWL = "owl",
}

#[cfg(test)]
#[expect(
    clippy::expect_used,
    reason = "a test fails by panicking; rule 28 covers non-test code"
)]
fn of_the_base_game(id: &str) -> &'static CreatureKind {
    let kind = crate::scripting::content::core().creature(id);
    kind.expect("the base game defines the kind")
}

/// A creature for the tests: a box of one block that a few hits remove.
#[cfg(test)]
pub const TEST_CUBE: CreatureKind = CreatureKind {
    id: "test:creature:cube",
    nature: Nature::Friendly,
    swims: false,
    home: &[],
    group: (1, 1),
    health: 3.0,
    grown: Form {
        width: 1.0,
        height: 1.0,
        hit: Hit {
            width: 1.0,
            length: 1.0,
            height: 1.0,
        },
        model: "test:model/creature/cube",
    },
    young: None,
    hunts: None,
    flies: None,
    strikes: None,
    wanders: None,
    area: None,
    flees: None,
    shoots: None,
    blasts: None,
    leaps: false,
    defends: None,
    drops: &[],
    calls: None,
    chitters: None,
    gait: None,
    habit: None,
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::{IdKind, is_id_of};

    // game-mechanics/BLOCKS.md, Ids: a creature kind's id is of the kind
    // `creature`, and every kind has exactly one.
    #[test]
    fn every_creature_kind_has_an_id_of_its_own_of_the_kind_creature() {
        let mut ids = std::collections::HashSet::new();
        for kind in all() {
            assert!(
                is_id_of(kind.id, IdKind::Creature),
                "{} is a creature id",
                kind.id
            );
            assert!(ids.insert(kind.id), "{} is there twice", kind.id);
        }
    }

    // game-mechanics/CREATURES.md, Friendly creatures and wolves: young ones
    // appear among the friendly creatures; Creatures: sizes: no other kind
    // has young, and a young one is smaller.
    #[test]
    fn every_friendly_kind_and_no_other_has_a_smaller_young_form() {
        for kind in all() {
            assert_eq!(
                kind.young.is_some(),
                kind.nature == Nature::Friendly,
                "{}",
                kind.id
            );
            if let Some(young) = kind.young {
                assert!(young.width < kind.grown.width, "{}", kind.id);
                assert!(young.height < kind.grown.height, "{}", kind.id);
            }
        }
    }
}
