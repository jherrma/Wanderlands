//! The creature kinds the game knows (`specification/MOBS.md`, The MVP
//! creatures), with their health, sizes and hit boxes
//! (`game-mechanics/CREATURES.md`) and the biomes they live in.

use crate::difficulty::Difficulty;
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

/// One that hunts at `speed`. Every hostile kind sees equally far.
const fn hunter(speed: f32) -> Option<Hunter> {
    Some(Hunter {
        speed,
        sees: 16.0,
        climbs: None,
    })
}

/// How a kind strikes up close (`game-mechanics/CREATURES.md`, Hostile
/// creatures: damage, Friendly creatures and wolves, Wolves).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Strike {
    /// The health points it takes on peaceful, easy, medium and hard.
    damages: [f32; 4],
    /// The ticks from the start of one strike to the start of the next.
    pub every: u32,
}

impl Strike {
    /// The health points it takes on `difficulty`.
    pub fn damage(&self, difficulty: Difficulty) -> f32 {
        let [peaceful, easy, medium, hard] = self.damages;
        match difficulty {
            Difficulty::Peaceful => peaceful,
            Difficulty::Easy => easy,
            Difficulty::Medium => medium,
            Difficulty::Hard => hard,
        }
    }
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
}

impl CreatureKind {
    /// Its form, `young` or grown; the grown one for a kind with no young.
    pub fn form(&self, young: bool) -> Form {
        self.young.filter(|_| young).unwrap_or(self.grown)
    }
}

/// A form `width` wide and `height` high, whose hit box is `hit` wide, long
/// and high.
const fn form(model: &'static str, (width, height): (f32, f32), hit: [f32; 3]) -> Form {
    let [hit_width, length, hit_height] = hit;
    Form {
        width,
        height,
        hit: Hit {
            width: hit_width,
            length,
            height: hit_height,
        },
        model,
    }
}

/// A kind of the land that has no young.
const fn without_young(
    id: &'static str,
    nature: Nature,
    home: &'static [Biome],
    health: f32,
    grown: Form,
) -> CreatureKind {
    CreatureKind {
        id,
        nature,
        swims: false,
        home,
        health,
        grown,
        young: None,
        hunts: None,
        flies: None,
        strikes: None,
        wanders: None,
        area: None,
        flees: None,
    }
}

/// A friendly kind of the land.
const fn animal(
    id: &'static str,
    home: &'static [Biome],
    health: f32,
    grown: Form,
    young: Form,
) -> CreatureKind {
    CreatureKind {
        id,
        nature: Nature::Friendly,
        swims: false,
        home,
        health,
        grown,
        young: Some(young),
        hunts: None,
        flies: None,
        strikes: None,
        wanders: None,
        area: Some(16.0),
        flees: None,
    }
}

pub const COW: CreatureKind = CreatureKind {
    wanders: Some(1.0),
    flees: Some(3.0),
    ..animal(
        "wanderlands:creature:cow",
        &[Biome::Plains, Biome::Forest],
        10.0,
        form(
            "wanderlands:model/creature/cow",
            (0.9, 1.4),
            [0.9, 1.65, 1.4],
        ),
        form(
            "wanderlands:model/creature/cow_young",
            (0.45, 0.7),
            [0.51, 0.83, 0.7],
        ),
    )
};

pub const PIG: CreatureKind = CreatureKind {
    wanders: Some(1.0),
    flees: Some(3.5),
    ..animal(
        "wanderlands:creature:pig",
        &[Biome::Plains, Biome::Forest],
        10.0,
        form(
            "wanderlands:model/creature/pig",
            (0.9, 0.9),
            [0.77, 1.48, 0.9],
        ),
        form(
            "wanderlands:model/creature/pig_young",
            (0.45, 0.45),
            [0.39, 0.71, 0.45],
        ),
    )
};

pub const SHEEP: CreatureKind = CreatureKind {
    wanders: Some(1.0),
    flees: Some(3.0),
    ..animal(
        "wanderlands:creature:sheep",
        &[Biome::Plains, Biome::Mountains],
        8.0,
        form(
            "wanderlands:model/creature/sheep",
            (0.9, 1.3),
            [0.87, 1.61, 1.3],
        ),
        form(
            "wanderlands:model/creature/sheep_young",
            (0.45, 0.65),
            [0.52, 0.72, 0.65],
        ),
    )
};

pub const CHICKEN: CreatureKind = CreatureKind {
    wanders: Some(1.0),
    flees: Some(3.0),
    ..animal(
        "wanderlands:creature:chicken",
        &[Biome::Plains, Biome::Forest],
        4.0,
        form(
            "wanderlands:model/creature/chicken",
            (0.4, 0.7),
            [0.4, 0.7, 0.7],
        ),
        form(
            "wanderlands:model/creature/chicken_young",
            (0.3, 0.4),
            [0.33, 0.47, 0.4],
        ),
    )
};

pub const HORSE: CreatureKind = CreatureKind {
    wanders: Some(1.2),
    flees: Some(8.0),
    ..animal(
        "wanderlands:creature:horse",
        &[Biome::Plains],
        20.0,
        form(
            "wanderlands:model/creature/horse",
            (0.64, 1.9),
            [0.64, 2.21, 1.9],
        ),
        form(
            "wanderlands:model/creature/horse_young",
            (0.31, 1.0),
            [0.31, 1.0, 1.0],
        ),
    )
};

pub const FISH: CreatureKind = CreatureKind {
    wanders: Some(2.0),
    flees: Some(4.0),
    swims: true,
    ..animal(
        "wanderlands:creature:fish",
        &[Biome::Ocean],
        4.0,
        form(
            "wanderlands:model/creature/fish",
            (0.5, 0.3),
            [0.3, 0.5, 0.3],
        ),
        form(
            "wanderlands:model/creature/fish_young",
            (0.25, 0.15),
            [0.15, 0.28, 0.15],
        ),
    )
};

/// Whom it fights is in [`super::wolves`].
pub const WOLF: CreatureKind = CreatureKind {
    wanders: Some(1.5),
    area: Some(32.0),
    // The same on every difficulty.
    strikes: Some(Strike {
        damages: [4.0; 4],
        every: 20,
    }),
    ..without_young(
        "wanderlands:creature:wolf",
        Nature::Neutral,
        &[Biome::Forest, Biome::Mountains],
        8.0,
        form(
            "wanderlands:model/creature/wolf",
            (0.6, 0.85),
            [0.55, 1.79, 0.85],
        ),
    )
};

pub const GLOOMER: CreatureKind = CreatureKind {
    hunts: hunter(5.5),
    strikes: Some(Strike {
        damages: [0.0, 3.0, 4.0, 6.0],
        every: 30,
    }),
    wanders: Some(1.5),
    ..without_young(
        "wanderlands:creature:gloomer",
        Nature::Hostile,
        &[],
        20.0,
        form(
            "wanderlands:model/creature/gloomer",
            (0.6, 1.8),
            [0.93, 1.21, 1.8],
        ),
    )
};

/// Its body is longer than the room it takes: it bends around corners
/// (`specification/MOBS.md`, Hostile creatures), so only its width stands in
/// the way of blocks.
pub const MURKLING: CreatureKind = CreatureKind {
    hunts: Some(Hunter {
        speed: 6.0,
        sees: 16.0,
        climbs: Some(2.5),
    }),
    strikes: Some(Strike {
        damages: [0.0, 2.0, 3.0, 4.0],
        every: 20,
    }),
    wanders: Some(1.5),
    ..without_young(
        "wanderlands:creature:murkling",
        Nature::Hostile,
        &[],
        12.0,
        form(
            "wanderlands:model/creature/murkling",
            (0.8, 0.8),
            [0.8, 1.8, 0.8],
        ),
    )
};

pub const ARCHER: CreatureKind = CreatureKind {
    hunts: hunter(5.0),
    wanders: Some(1.0),
    ..without_young(
        "wanderlands:creature:archer",
        Nature::Hostile,
        &[],
        16.0,
        form(
            "wanderlands:model/creature/archer",
            (0.6, 1.8),
            [0.81, 0.93, 1.8],
        ),
    )
};

pub const CACKLER: CreatureKind = CreatureKind {
    hunts: hunter(5.5),
    wanders: Some(1.5),
    ..without_young(
        "wanderlands:creature:cackler",
        Nature::Hostile,
        &[],
        16.0,
        form(
            "wanderlands:model/creature/cackler",
            (0.6, 1.8),
            [0.78, 0.72, 1.8],
        ),
    )
};

/// A bird, which is about by day. The game spec gives the health and the size of
/// each; the rest of its sizes are those of its model, and a flying one takes no
/// more room than a sitting one, as its wings give way.
const fn day_bird(id: &'static str, health: f32, sitting: Form, flying: Form) -> CreatureKind {
    CreatureKind {
        flies: Some(Flier {
            flying,
            by_night: false,
        }),
        ..without_young(id, Nature::Bird, &[], health, sitting)
    }
}

pub const SPARROW: CreatureKind = day_bird(
    "wanderlands:creature:sparrow",
    2.0,
    form(
        "wanderlands:model/creature/sparrow",
        (0.19, 0.22),
        [0.19, 0.25, 0.22],
    ),
    form(
        "wanderlands:model/creature/sparrow_flying",
        (0.19, 0.22),
        [0.49, 0.32, 0.17],
    ),
);

pub const ROBIN: CreatureKind = day_bird(
    "wanderlands:creature:robin",
    2.0,
    form(
        "wanderlands:model/creature/robin",
        (0.21, 0.3),
        [0.21, 0.28, 0.3],
    ),
    form(
        "wanderlands:model/creature/robin_flying",
        (0.21, 0.3),
        [0.5, 0.32, 0.2],
    ),
);

pub const BLACKBIRD: CreatureKind = day_bird(
    "wanderlands:creature:blackbird",
    2.0,
    form(
        "wanderlands:model/creature/blackbird",
        (0.21, 0.32),
        [0.21, 0.4, 0.32],
    ),
    form(
        "wanderlands:model/creature/blackbird_flying",
        (0.21, 0.32),
        [0.61, 0.5, 0.19],
    ),
);

pub const BLUE_TIT: CreatureKind = day_bird(
    "wanderlands:creature:blue_tit",
    2.0,
    form(
        "wanderlands:model/creature/blue_tit",
        (0.19, 0.22),
        [0.19, 0.25, 0.22],
    ),
    form(
        "wanderlands:model/creature/blue_tit_flying",
        (0.19, 0.22),
        [0.43, 0.32, 0.16],
    ),
);

const OWL_FLYING: Form = form(
    "wanderlands:model/creature/owl_flying",
    (0.29, 0.5),
    [0.93, 0.62, 0.31],
);

/// The bird of the night.
pub const OWL: CreatureKind = CreatureKind {
    flies: Some(Flier {
        flying: OWL_FLYING,
        by_night: true,
    }),
    ..day_bird(
        "wanderlands:creature:owl",
        4.0,
        form(
            "wanderlands:model/creature/owl",
            (0.29, 0.5),
            [0.29, 0.32, 0.5],
        ),
        OWL_FLYING,
    )
};

/// Every creature kind of the base game.
pub const KINDS: &[CreatureKind] = &[
    COW, PIG, SHEEP, CHICKEN, HORSE, FISH, WOLF, GLOOMER, MURKLING, ARCHER, CACKLER, SPARROW,
    ROBIN, BLACKBIRD, BLUE_TIT, OWL,
];

/// A creature for the tests: a box of one block that a few hits remove.
#[cfg(test)]
pub const TEST_CUBE: CreatureKind = without_young(
    "test:creature:cube",
    Nature::Friendly,
    &[],
    3.0,
    form("test:model/creature/cube", (1.0, 1.0), [1.0, 1.0, 1.0]),
);

/// The creature kind with this full id, if the game knows it.
pub fn kind(id: &str) -> Option<&'static CreatureKind> {
    KINDS.iter().find(|kind| kind.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::{IdKind, is_id_of};

    // game-mechanics/BLOCKS.md, Ids: a creature kind's id is of the kind
    // `creature`, and every kind has exactly one.
    #[test]
    fn every_creature_kind_has_an_id_of_its_own_of_the_kind_creature() {
        let mut ids = std::collections::HashSet::new();
        for kind in KINDS {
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
        for kind in KINDS {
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
