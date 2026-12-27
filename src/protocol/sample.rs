//! Messages made up at random, for the tests: every value a field can have is
//! possible, its smallest and largest more often than chance.

#![expect(
    clippy::expect_used,
    reason = "a test fails by panicking; rule 28 covers non-test code"
)]

use bevy::math::{IVec2, IVec3, Vec2, Vec3};

use super::*;
use crate::blocks::state::BlockStates;
use crate::difficulty::Difficulty;
use crate::modes::GameMode;
use crate::world::block_world::{CHUNK_PLACES, CHUNK_WIDTH, HIGHEST_LEVEL, LOWEST_LEVEL};

/// Numbers that look random and are the same in every run (SplitMix64).
pub struct Dice(u64);

impl Dice {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        mixed ^ (mixed >> 31)
    }

    /// A number from 0 and below `end`.
    pub fn below(&mut self, end: u64) -> u64 {
        self.next() % end
    }

    /// A number from `low` to `high`, often one of the two.
    pub fn between(&mut self, low: i64, high: i64) -> i64 {
        match self.below(4) {
            0 => low,
            1 => high,
            _ => low + self.below((high - low) as u64 + 1) as i64,
        }
    }

    /// A number from `-most` to `most`, often one of the two.
    fn around_zero(&mut self, most: f32) -> f32 {
        let part = self.between(-1_000_000, 1_000_000) as f32 / 1_000_000.0;
        part * most
    }

    fn one_of<T: Copy>(&mut self, all: &[T]) -> T {
        all[self.below(all.len() as u64) as usize]
    }
}

/// Something that can be made up at random.
pub trait Sample {
    fn sample(dice: &mut Dice) -> Self;
}

impl Sample for bool {
    fn sample(dice: &mut Dice) -> Self {
        dice.below(2) == 0
    }
}

macro_rules! sample_numbers {
    ($($number:ty)*) => {$(
        impl Sample for $number {
            fn sample(dice: &mut Dice) -> Self {
                match dice.below(4) {
                    0 => 0,
                    1 => <$number>::MAX,
                    _ => dice.next() as $number,
                }
            }
        }
    )*};
}
sample_numbers!(u8 u16 u32 u64);

impl<const LENGTH: usize> Sample for [u8; LENGTH] {
    fn sample(dice: &mut Dice) -> Self {
        std::array::from_fn(|_| u8::sample(dice))
    }
}

impl<T: Sample> Sample for Option<T> {
    fn sample(dice: &mut Dice) -> Self {
        bool::sample(dice).then(|| T::sample(dice))
    }
}

impl<T: Sample> Sample for Secret<T> {
    fn sample(dice: &mut Dice) -> Self {
        Secret(T::sample(dice))
    }
}

impl<const MAX: usize> Sample for Text<MAX> {
    fn sample(dice: &mut Dice) -> Self {
        // Letters of one to four bytes.
        let length = dice.between(0, MAX.min(40) as i64);
        let text: String = (0..length)
            .map(|_| dice.one_of(&['a', 'Z', '7', '_', 'ß', '語', '🐈']))
            .collect();
        Text::new(&text).expect("the text is short enough")
    }
}

impl<T: Sample, const MAX: usize> Sample for List<T, MAX> {
    fn sample(dice: &mut Dice) -> Self {
        let length = dice.between(0, MAX.min(5) as i64);
        let entries = (0..length).map(|_| T::sample(dice)).collect();
        List::new(entries).expect("the list is short enough")
    }
}

impl<const LOW: u32, const HIGH: u32> Sample for Within<LOW, HIGH> {
    fn sample(dice: &mut Dice) -> Self {
        let number = dice.between(i64::from(LOW), i64::from(HIGH));
        Within::new(number as u32).expect("the number is in the range")
    }
}

impl Sample for EntityId {
    fn sample(dice: &mut Dice) -> Self {
        EntityId(u64::sample(dice))
    }
}

impl Sample for Kind {
    fn sample(dice: &mut Dice) -> Self {
        Kind(u16::sample(dice))
    }
}

impl Sample for FullId {
    fn sample(dice: &mut Dice) -> Self {
        let kind = dice.one_of(&["block", "item", "fluid", "creature"]);
        let id = format!("wanderlands:{kind}:thing_{}", dice.below(1000));
        FullId::new(&id).expect("the id is valid")
    }
}

impl Sample for States {
    fn sample(dice: &mut Dice) -> Self {
        let mut states = BlockStates::new();
        for name in ["age", "facing", "tree_type"] {
            if bool::sample(dice) {
                let value = format!("value_{}", dice.below(20));
                states.set(name, &value).expect("the state is valid");
            }
        }
        States(states)
    }
}

impl Sample for BlockPlace {
    fn sample(dice: &mut Dice) -> Self {
        let side = |dice: &mut Dice| dice.between(i32::MIN.into(), i32::MAX.into()) as i32;
        let level = dice.between(LOWEST_LEVEL.into(), HIGHEST_LEVEL.into()) as i32;
        let place = IVec3::new(side(dice), level, side(dice));
        BlockPlace::new(place).expect("the place is in the world")
    }
}

impl Sample for ChunkPlace {
    fn sample(dice: &mut Dice) -> Self {
        let low = i64::from(i32::MIN / CHUNK_WIDTH);
        let mut side = || dice.between(low, -low - 1) as i32;
        ChunkPlace::new(IVec2::new(side(), side())).expect("the chunk is in the world")
    }
}

impl Sample for Point {
    fn sample(dice: &mut Dice) -> Self {
        let mut part = || dice.around_zero(2_147_483_648.0);
        Point::new(Vec3::new(part(), part(), part())).expect("the point is in the world")
    }
}

impl Sample for Turn {
    fn sample(dice: &mut Dice) -> Self {
        use std::f32::consts::{FRAC_PI_2, TAU};
        Turn::new(dice.around_zero(TAU), dice.around_zero(FRAC_PI_2)).expect("the turn is in range")
    }
}

impl Sample for Stick {
    fn sample(dice: &mut Dice) -> Self {
        let mut part = || dice.around_zero(1.0);
        Stick::new(Vec2::new(part(), part())).expect("the stick is in range")
    }
}

impl Sample for Finite {
    fn sample(dice: &mut Dice) -> Self {
        Finite::new(dice.around_zero(f32::MAX)).expect("the number is finite")
    }
}

impl Sample for HealthPoints {
    fn sample(dice: &mut Dice) -> Self {
        HealthPoints::new(dice.around_zero(20.0).abs()).expect("the health is in range")
    }
}

macro_rules! sample_one_of {
    ($($kind:ident: $($value:ident)*;)*) => {$(
        impl Sample for $kind {
            fn sample(dice: &mut Dice) -> Self {
                dice.one_of(&[$($kind::$value,)*])
            }
        }
    )*};
}
sample_one_of! {
    Difficulty: Peaceful Easy Medium Hard;
    GameMode: Survival Creative;
    AilmentKind: Poisoned Burning;
    Identity: Username SignIn;
    Face: East West Up Down South North;
    Click: Left Right Most Across;
    ReturnPlace: SpawnPoint WorldStart;
    ScreenKind: Inventory Workbench Furnace Chest LargeChest;
}

impl Sample for ErrorCode {
    fn sample(dice: &mut Dice) -> Self {
        dice.one_of(ErrorCode::ALL)
    }
}

impl Sample for DenyCode {
    fn sample(dice: &mut Dice) -> Self {
        dice.one_of(DenyCode::ALL)
    }
}

impl Sample for SlotPlace {
    fn sample(dice: &mut Dice) -> Self {
        match dice.below(10) {
            0 => SlotPlace::Hotbar(Within::sample(dice)),
            1 => SlotPlace::Backpack(Within::sample(dice)),
            2 => SlotPlace::Crafting(Within::sample(dice)),
            3 => SlotPlace::CraftingOutput,
            4 => SlotPlace::FurnaceInput,
            5 => SlotPlace::FurnaceFuel,
            6 => SlotPlace::FurnaceOutput,
            7 => SlotPlace::Chest(Within::sample(dice)),
            8 => SlotPlace::Pointer,
            _ => SlotPlace::ItemList(Look::sample(dice)),
        }
    }
}

impl Sample for EntityLook {
    fn sample(dice: &mut Dice) -> Self {
        match dice.below(5) {
            0 => EntityLook::Player {
                username: Text::sample(dice),
                holds: Option::sample(dice),
            },
            1 => EntityLook::Creature {
                kind: Kind::sample(dice),
                young: bool::sample(dice),
            },
            2 => EntityLook::LyingItem(Stack::sample(dice)),
            3 => EntityLook::Arrow,
            _ => EntityLook::FallingBlock(Look::sample(dice)),
        }
    }
}

impl Sample for UseTarget {
    fn sample(dice: &mut Dice) -> Self {
        match dice.below(3) {
            0 => UseTarget::Nothing,
            1 => UseTarget::Block {
                place: BlockPlace::sample(dice),
                face: Face::sample(dice),
            },
            _ => UseTarget::Entity(EntityId::sample(dice)),
        }
    }
}

impl Sample for Players {
    fn sample(dice: &mut Dice) -> Self {
        let player = Present::sample(dice);
        if bool::sample(dice) {
            Players::Joined(player)
        } else {
            Players::Left(player)
        }
    }
}

impl Sample for Words {
    fn sample(dice: &mut Dice) -> Self {
        if bool::sample(dice) {
            Words::Plain(Text::sample(dice))
        } else {
            Words::Key {
                key: Text::sample(dice),
                values: List::sample(dice),
            }
        }
    }
}

impl Sample for Land {
    fn sample(dice: &mut Dice) -> Self {
        let palette: Vec<Look> = (0..1 + dice.below(20))
            .map(|_| Look::sample(dice))
            .collect();
        let places = (0..CHUNK_PLACES)
            .map(|_| dice.below(palette.len() as u64) as u16)
            .collect();
        let fluids = (0..dice.below(200) as u16)
            .map(|at| FluidAt {
                place: at * 300,
                level: Within::sample(dice),
            })
            .collect();
        Land::new(palette, places, fluids).expect("the land is whole")
    }
}

/// Bytes that need not be land: a message is read without unpacking them.
impl Sample for PackedLand {
    fn sample(dice: &mut Dice) -> Self {
        PackedLand::of((0..dice.below(100)).map(|_| u8::sample(dice)).collect())
    }
}
