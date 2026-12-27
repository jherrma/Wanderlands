//! Reading the tables of numbers the scripts of world generation give, each number checked against
//! the bounds within which the game can use it.

use mlua::{Table, Value};

use super::super::content::{bad, number_of, optional_bool, required_string, valid_block_id};

/// One table of a script, with where in the script's answer it is, for errors.
pub(super) struct Part<'a> {
    table: Table,
    at: String,
    is_block: &'a dyn Fn(&str) -> bool,
}

/// A whole number that fits into the kinds of numbers world generation counts with.
pub(super) trait Whole: Copy {
    fn of(number: f64) -> Self;
}

macro_rules! whole {
    ($($kind:ty),*) => {$(
        impl Whole for $kind {
            fn of(number: f64) -> Self {
                number as $kind
            }
        }
    )*};
}
whole!(i32, i64, u32, u64, usize);

impl<'a> Part<'a> {
    /// All a script gave.
    pub(super) fn whole(table: Table, is_block: &'a dyn Fn(&str) -> bool) -> Part<'a> {
        Part {
            table,
            at: String::new(),
            is_block,
        }
    }

    /// `key` with where it is.
    fn name(&self, key: &str) -> String {
        format!("{}{key}", self.at)
    }

    fn inner(&self, value: Value, key: &str) -> mlua::Result<Part<'a>> {
        match value {
            Value::Table(table) => Ok(Part {
                table,
                at: format!("{}.", self.name(key)),
                is_block: self.is_block,
            }),
            _ => Err(bad(format!("{} must be a table", self.name(key)))),
        }
    }

    /// The table `key`.
    pub(super) fn part(&self, key: &str) -> mlua::Result<Part<'a>> {
        self.inner(self.table.get(key)?, key)
    }

    /// The table `key`, if there is one.
    pub(super) fn optional_part(&self, key: &str) -> mlua::Result<Option<Part<'a>>> {
        if self.has(key)? {
            self.part(key).map(Some)
        } else {
            Ok(None)
        }
    }

    pub(super) fn has(&self, key: &str) -> mlua::Result<bool> {
        self.table.contains_key(key)
    }

    /// The names in the table, in no fixed order.
    pub(super) fn keys(&self) -> mlua::Result<Vec<String>> {
        self.table
            .pairs::<String, Value>()
            .map(|pair| pair.map(|(key, _)| key))
            .collect()
    }

    /// `table`, which the same script gave as `name` on its own.
    pub(super) fn beside(&self, table: Table, name: &str) -> Part<'a> {
        Part {
            table,
            at: format!("{name}."),
            is_block: self.is_block,
        }
    }

    /// The tables of this list, of which there are `least` to `most`.
    pub(super) fn items(&self, (least, most): (usize, usize)) -> mlua::Result<Vec<Part<'a>>> {
        self.sized((least, most))?;
        (1..=self.table.raw_len())
            .map(|i| self.inner(self.table.get(i)?, &i.to_string()))
            .collect()
    }

    /// The tables of the list `key`, of which there are `least` to `most`.
    pub(super) fn list(&self, key: &str, count: (usize, usize)) -> mlua::Result<Vec<Part<'a>>> {
        self.part(key)?.items(count)
    }

    fn sized(&self, (least, most): (usize, usize)) -> mlua::Result<()> {
        if (least..=most).contains(&self.table.raw_len()) {
            return Ok(());
        }
        let at = self.at.trim_end_matches('.');
        Err(bad(format!("{at} must be a list of {least} to {most}")))
    }

    fn checked(&self, value: Value, key: &str, (least, most): (f64, f64)) -> mlua::Result<f64> {
        let number = number_of(value, &self.name(key))?;
        if (least..=most).contains(&number) {
            Ok(number)
        } else {
            let name = self.name(key);
            Err(bad(format!("{name} must be from {least} to {most}")))
        }
    }

    /// The number `key`, between the two `bounds`.
    pub(super) fn number(&self, key: &str, bounds: (f64, f64)) -> mlua::Result<f64> {
        self.checked(self.table.get(key)?, key, bounds)
    }

    /// The number `key`, or `default` where it is left out.
    pub(super) fn number_or(
        &self,
        key: &str,
        default: f64,
        bounds: (f64, f64),
    ) -> mlua::Result<f64> {
        if self.has(key)? {
            self.number(key, bounds)
        } else {
            Ok(default)
        }
    }

    /// The whole number `key`, between the two `bounds`.
    pub(super) fn count<T: Whole>(&self, key: &str, bounds: (i32, i32)) -> mlua::Result<T> {
        self.whole_of(self.table.get(key)?, key, bounds)
    }

    /// The whole number `key`, if there is one.
    pub(super) fn optional_count<T: Whole>(
        &self,
        key: &str,
        bounds: (i32, i32),
    ) -> mlua::Result<Option<T>> {
        if self.has(key)? {
            self.count(key, bounds).map(Some)
        } else {
            Ok(None)
        }
    }

    fn whole_of<T: Whole>(
        &self,
        value: Value,
        key: &str,
        (least, most): (i32, i32),
    ) -> mlua::Result<T> {
        let number = self.checked(value, key, (f64::from(least), f64::from(most)))?;
        if number.fract() != 0.0 {
            return Err(bad(format!("{} must be a whole number", self.name(key))));
        }
        Ok(T::of(number))
    }

    /// The two values in braces at `key`.
    fn two(&self, key: &str) -> mlua::Result<(Part<'a>, Value, Value)> {
        let pair = self.part(key)?;
        pair.sized((2, 2))?;
        let (first, second) = (pair.table.get(1)?, pair.table.get(2)?);
        Ok((pair, first, second))
    }

    /// Two numbers in braces at `key`, between the two `bounds`, in any order.
    fn both(&self, key: &str, bounds: (f64, f64)) -> mlua::Result<(f64, f64)> {
        let (pair, first, second) = self.two(key)?;
        Ok((
            pair.checked(first, "1", bounds)?,
            pair.checked(second, "2", bounds)?,
        ))
    }

    /// The least and the most in braces at `key`.
    pub(super) fn range(&self, key: &str, bounds: (f64, f64)) -> mlua::Result<(f64, f64)> {
        let (least, most) = self.both(key, bounds)?;
        if least > most {
            return Err(self.wrong_way(key));
        }
        Ok((least, most))
    }

    /// Where something begins and where it is whole, in braces at `key`: two different numbers, the
    /// lower one first.
    pub(super) fn rise(&self, key: &str, bounds: (f64, f64)) -> mlua::Result<(f64, f64)> {
        let (from, to) = self.range(key, bounds)?;
        if from == to {
            return Err(bad(format!("the two of {} are equal", self.name(key))));
        }
        Ok((from, to))
    }

    fn wrong_way(&self, key: &str) -> mlua::Error {
        bad(format!("{} must have the lower one first", self.name(key)))
    }

    /// Two whole numbers in braces at `key`, in any order.
    pub(super) fn counts<T: Whole>(&self, key: &str, bounds: (i32, i32)) -> mlua::Result<(T, T)> {
        let (pair, first, second) = self.two(key)?;
        Ok((
            pair.whole_of(first, "1", bounds)?,
            pair.whole_of(second, "2", bounds)?,
        ))
    }

    /// The least and the most in braces at `key`, both whole numbers.
    pub(super) fn count_range<T: Whole + PartialOrd>(
        &self,
        key: &str,
        bounds: (i32, i32),
    ) -> mlua::Result<(T, T)> {
        let (least, most) = self.counts(key, bounds)?;
        if least > most {
            return Err(self.wrong_way(key));
        }
        Ok((least, most))
    }

    /// Rows of two numbers at `key`, the first of which grows from row to row.
    pub(super) fn rows(
        &self,
        key: &str,
        firsts: (f64, f64),
        seconds: (f64, f64),
    ) -> mlua::Result<Vec<(f64, f64)>> {
        let mut rows: Vec<(f64, f64)> = Vec::new();
        for row in self.list(key, (1, MOST_ROWS))? {
            row.sized((2, 2))?;
            let first = row.checked(row.table.get(1)?, "1", firsts)?;
            if rows.last().is_some_and(|&(before, _)| before >= first) {
                return Err(bad(format!(
                    "the first number of the rows of {} must grow",
                    self.name(key)
                )));
            }
            rows.push((first, row.checked(row.table.get(2)?, "2", seconds)?));
        }
        Ok(rows)
    }

    /// Whether `key` is true; false where it is left out.
    pub(super) fn flag(&self, key: &str) -> mlua::Result<bool> {
        optional_bool(&self.table, key, false)
    }

    pub(super) fn text(&self, key: &str) -> mlua::Result<String> {
        required_string(&self.table, key)
    }

    fn known_block(&self, id: &str, key: &str) -> mlua::Result<&'static str> {
        let name = self.name(key);
        let id = valid_block_id(id, &name)?;
        if (self.is_block)(id) {
            Ok(id)
        } else {
            Err(bad(format!("{name} `{id}` is not a known block")))
        }
    }

    /// The id of a block at `key`.
    pub(super) fn block(&self, key: &str) -> mlua::Result<&'static str> {
        self.known_block(&self.text(key)?, key)
    }

    /// The ids of the blocks of the list `key`.
    pub(super) fn blocks(&self, key: &str) -> mlua::Result<Vec<&'static str>> {
        let list = self.part(key)?;
        list.sized((1, MOST_ROWS))?;
        list.table
            .sequence_values::<String>()
            .map(|id| self.known_block(&id?, key))
            .collect()
    }
}

/// The most rows a list has.
const MOST_ROWS: usize = 64;
