//! A stack of items.

/// A number of items of one kind, by the kind's full id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemStack {
    pub id: String,
    pub count: u32,
}

impl ItemStack {
    pub fn new(id: &str, count: u32) -> Self {
        ItemStack {
            id: id.to_owned(),
            count,
        }
    }
}
