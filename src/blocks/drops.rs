//! What a broken block gives: a list of items, each with its count, its chance, the tool it takes
//! and the state of the block it needs. The lists are in the scripts (`data/scripts/core/blocks.lua`,
//! which explains them; `game-mechanics/BLOCKS.md`, Blocks: drops and tools); this reads them for one
//! broken block.

use crate::blocks::state::{BlockStates, TREE_TYPE};
use crate::blocks::tree_type::tree_of;
use crate::items::stack::ItemStack;
use crate::items::tools::{Material, Tool, ToolClass};

/// The tool a block, or one of its drops, takes: one of a class, made of one of some materials.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Needs {
    pub class: ToolClass,
    /// In the order of [`Material::ALL`]; at least one.
    pub materials: Vec<Material>,
}

impl Needs {
    /// Whether `tool` (`None` is the hand) is one.
    pub fn met_by(&self, tool: Option<Tool>) -> bool {
        tool.is_some_and(|tool| tool.class == self.class && self.materials.contains(&tool.material))
    }

    /// The one of the last material.
    pub fn tool(&self) -> Option<Tool> {
        self.materials.last().map(|&material| Tool {
            class: self.class,
            material,
        })
    }
}

/// A state of a block that is a whole number, such as the growth stage of a crop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NumberState {
    pub name: &'static str,
    pub least: u32,
    pub most: u32,
}

impl NumberState {
    /// Its value in `states`: the least where they hold none, or none from the least to the most,
    /// as a damaged save could (`AGENTS.md` rule 28).
    pub fn of(self, states: &BlockStates) -> u32 {
        states
            .get(self.name)
            .and_then(|value| value.parse().ok())
            .filter(|number| (self.least..=self.most).contains(number))
            .unwrap_or(self.least)
    }
}

/// How many of an item a block gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Count {
    Exactly(u32),
    /// From the first to the second, each as likely.
    Between(u32, u32),
    /// As many as this state of the block says.
    State(NumberState),
}

/// How often a block gives an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chance {
    /// For one of so many draws, at least 1.
    OneIn(u32),
    /// For every draw below this one.
    Below(u64),
}

impl Chance {
    fn holds(self, draw: u64) -> bool {
        match self {
            Chance::OneIn(blocks) => draw.is_multiple_of(u64::from(blocks)),
            Chance::Below(limit) => draw < limit,
        }
    }
}

/// The tree type of an item a block gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemTree {
    /// The item has none.
    None,
    /// The item stands for the block itself and takes over what the block says, if it says any.
    Same,
    /// The item is another one of the same tree: oak for a block that says none
    /// (`specification/BLOCKS.md`, Trees: Oak), and no item at all for a tree type the game does
    /// not know.
    Kin,
}

/// One item a broken block may give.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DropDef {
    /// The full id of the item.
    pub item: &'static str,
    pub count: Count,
    /// `None` for an item that is given always.
    pub chance: Option<Chance>,
    /// The tool it takes besides what the block needs.
    pub needs: Option<Needs>,
    /// The number each of these states of the block must be.
    pub when: Vec<(NumberState, u32)>,
    /// Whether it is given only where nothing before it in the list is.
    pub otherwise: bool,
    pub tree: ItemTree,
}

impl DropDef {
    /// One of the item `item`, always.
    pub fn one(item: &'static str) -> DropDef {
        DropDef {
            item,
            count: Count::Exactly(1),
            chance: None,
            needs: None,
            when: Vec::new(),
            otherwise: false,
            tree: ItemTree::None,
        }
    }

    /// Whether it is one of the item for every breaker and in every state, by no chance.
    pub fn is_plain(&self) -> bool {
        let one = DropDef::one(self.item);
        let otherwise = self.otherwise;
        *self == DropDef { otherwise, ..one }
    }
}

/// What a broken block gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drops {
    /// Whether every chance and every count takes a draw of its own. Else one draw decides all.
    pub apart: bool,
    pub list: Vec<DropDef>,
}

impl Drops {
    /// The stacks a block in the states `states` gives to `tool` (`None` is the hand). `next` gives
    /// the draws, each of 64 random bits: one, or for a list whose items are drawn apart one for
    /// each chance and each count in the order of the list, whatever becomes of the item.
    pub fn given(
        &self,
        states: &BlockStates,
        tool: Option<Tool>,
        mut next: impl FnMut() -> u64,
    ) -> Vec<ItemStack> {
        let one = (!self.apart).then(&mut next);
        let mut draw = || one.unwrap_or_else(&mut next);
        let mut stacks = Vec::new();
        for (place, drop) in (0..u64::BITS).zip(&self.list) {
            let hit = drop.chance.is_none_or(|chance| chance.holds(draw()));
            let count = match drop.count {
                Count::Exactly(count) => count,
                Count::State(state) => state.of(states),
                Count::Between(least, most) => {
                    // The counts of one draw each start at a bit of their own.
                    let bits = if self.apart { draw() } else { draw() >> place };
                    let more = bits % (u64::from(most.saturating_sub(least)) + 1);
                    least.saturating_add(u32::try_from(more).unwrap_or(0))
                }
            };
            let given = hit
                && !(drop.otherwise && !stacks.is_empty())
                && drop.needs.as_ref().is_none_or(|needs| needs.met_by(tool))
                && drop.when.iter().all(|(state, is)| state.of(states) == *is);
            if !given {
                continue;
            }
            let tree = match drop.tree {
                ItemTree::None => None,
                ItemTree::Same => states.get(TREE_TYPE),
                ItemTree::Kin => match tree_of(states) {
                    Some(tree) => Some(tree.state_value()),
                    None => continue,
                },
            };
            let stack = ItemStack::new(drop.item, count);
            stacks.push(
                match tree.map(|tree| BlockStates::new().with(TREE_TYPE, tree)) {
                    Some(Ok(states)) => stack.with_states(states),
                    _ => stack,
                },
            );
        }
        stacks
    }

    /// Whether a block in the states `states` gives something to `tool` (`None` is the hand)
    /// whatever the draws are.
    pub fn always_given(&self, states: &BlockStates, tool: Option<Tool>) -> bool {
        self.list.iter().any(|drop| {
            drop.chance.is_none()
                && drop.needs.as_ref().is_none_or(|needs| needs.met_by(tool))
                && drop.when.iter().all(|(state, is)| state.of(states) == *is)
        })
    }
}
