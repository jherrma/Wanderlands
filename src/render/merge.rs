//! Joining neighbouring faces of the same look into larger faces before
//! they are sent to the graphics chip (issue #672): a meadow, a cliff or the
//! surface of the sea is made of many small squares where a few large ones
//! show the same. Two faces are joined only where nothing the player sees
//! changes: they lie in one plane, face the same way, are each a whole
//! square of a block, show their texture the same way round and have one
//! colour at every corner. The joined face repeats the texture once per
//! block, as the faces it stands for did.

use std::collections::{BTreeMap, HashMap};

use bevy::prelude::*;

use super::flat_world::Faces;

/// What faces must share to be joined: their outward direction, the level
/// of their plane along it, the texture coordinates of their corners, the
/// colour of their corners and the cut into two triangles, each as bits.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct Kin {
    normal: [i32; 3],
    plane: i32,
    uvs: [[u32; 2]; 4],
    colour: Option<[u32; 4]>,
    order: [u32; 6],
    /// For each corner, whether it lies at the far end of the face along
    /// the first and the second axis across it.
    corners: [[bool; 2]; 4],
}

/// The two axes across a face whose outward direction runs along `axis`.
fn across(axis: usize) -> (usize, usize) {
    match axis {
        0 => (1, 2),
        1 => (0, 2),
        _ => (0, 1),
    }
}

/// The face `quad` of `faces` as a joinable square: what it shares with its
/// kin, and the block square it covers, along the two axes across it. `None`
/// for a face that is no whole square of a block in an axis plane, such as a
/// plant's crossed faces or the sloped top of flowing water, or whose corners
/// differ in colour.
fn as_square(faces: &Faces, quad: usize) -> Option<(Kin, IVec2)> {
    let first = quad * 4;
    let corners: [[f32; 3]; 4] = std::array::from_fn(|c| faces.positions[first + c]);
    let normal = faces.normals[first];
    if (1..4).any(|c| faces.normals[first + c] != normal) {
        return None;
    }
    let axis = normal.iter().position(|n| n.abs() == 1.0)?;
    if normal.iter().filter(|n| **n != 0.0).count() != 1 {
        return None;
    }
    let plane = corners[0][axis];
    if plane.fract() != 0.0 || corners.iter().any(|c| c[axis] != plane) {
        return None;
    }
    let (a, b) = across(axis);
    let low = [a, b].map(|k| corners.iter().map(|c| c[k]).fold(f32::MAX, f32::min));
    if low.iter().any(|l| l.fract() != 0.0) {
        return None;
    }
    let mut at = [[false; 2]; 4];
    for (c, corner) in corners.iter().enumerate() {
        for (n, k) in [a, b].into_iter().enumerate() {
            match corner[k] - low[n] {
                0.0 => {}
                1.0 => at[c][n] = true,
                _ => return None,
            }
        }
    }
    // The four corners of a square, each once.
    let mut seen = [[false; 2]; 2];
    for corner in at {
        seen[usize::from(corner[0])][usize::from(corner[1])] = true;
    }
    if seen.iter().flatten().any(|s| !s) {
        return None;
    }
    let colour = match faces.colors.get(first..first + 4) {
        Some(colours) => {
            if colours.iter().any(|c| *c != colours[0]) {
                return None;
            }
            Some(colours[0].map(f32::to_bits))
        }
        None if faces.colors.is_empty() => None,
        None => return None,
    };
    let base = u32::try_from(first).ok()?;
    let order: [u32; 6] = std::array::from_fn(|i| {
        faces
            .indices
            .get(quad * 6 + i)
            .map_or(u32::MAX, |index| index.wrapping_sub(base))
    });
    let kin = Kin {
        normal: normal.map(|n| n as i32),
        plane: plane as i32,
        uvs: std::array::from_fn(|c| faces.uvs[first + c].map(f32::to_bits)),
        colour,
        order,
        corners: at,
    };
    Some((kin, IVec2::new(low[0] as i32, low[1] as i32)))
}

/// The squares `cells` joined into rectangles, each as its lowest square and
/// its size in squares: rows along the first axis first, then as many rows
/// of the same span as follow along the second.
fn rectangles(cells: &mut Vec<IVec2>) -> Vec<(IVec2, IVec2)> {
    cells.sort_by_key(|c| (c.y, c.x));
    cells.dedup();
    let mut left: HashMap<IVec2, bool> = cells.iter().map(|c| (*c, true)).collect();
    let mut out = Vec::new();
    for &start in cells.iter() {
        if left.get(&start) != Some(&true) {
            continue;
        }
        let free = |left: &HashMap<IVec2, bool>, c: IVec2| left.get(&c) == Some(&true);
        let mut width = 1;
        while free(&left, start + IVec2::new(width, 0)) {
            width += 1;
        }
        let mut height = 1;
        'rows: loop {
            for dx in 0..width {
                if !free(&left, start + IVec2::new(dx, height)) {
                    break 'rows;
                }
            }
            height += 1;
        }
        for dy in 0..height {
            for dx in 0..width {
                left.insert(start + IVec2::new(dx, dy), false);
            }
        }
        out.push((start, IVec2::new(width, height)));
    }
    out
}

impl Faces {
    /// The same faces with neighbouring squares of the same kin joined into
    /// rectangles; faces that cannot be joined are kept as they are. Only
    /// what the graphics chip draws: the faces' blocks are not kept.
    pub(super) fn joined(&self) -> Faces {
        let mut out = Faces::default();
        let quads = self.positions.len() / 4;
        if self.normals.len() != quads * 4
            || self.uvs.len() != quads * 4
            || self.indices.len() != quads * 6
        {
            return self.clone();
        }
        let mut kins: BTreeMap<Kin, Vec<IVec2>> = BTreeMap::new();
        for quad in 0..quads {
            match as_square(self, quad) {
                Some((kin, cell)) => kins.entry(kin).or_default().push(cell),
                None => out.copy_quad(self, quad),
            }
        }
        for (kin, mut cells) in kins {
            for (low, size) in rectangles(&mut cells) {
                out.push_rectangle(&kin, low, size);
            }
        }
        out
    }

    /// Copies the face `quad` of `from` as it is.
    fn copy_quad(&mut self, from: &Faces, quad: usize) {
        let Ok(first) = u32::try_from(self.positions.len()) else {
            return;
        };
        let at = quad * 4;
        self.positions
            .extend_from_slice(&from.positions[at..at + 4]);
        self.normals.extend_from_slice(&from.normals[at..at + 4]);
        self.uvs.extend_from_slice(&from.uvs[at..at + 4]);
        if let Some(colours) = from.colors.get(at..at + 4) {
            self.colors.extend_from_slice(colours);
        }
        let base = at as u32;
        self.indices.extend(
            from.indices[quad * 6..quad * 6 + 6]
                .iter()
                .map(|i| first + i.wrapping_sub(base)),
        );
    }

    /// Adds the rectangle of `size` squares from the square `low` of faces of
    /// the kin `kin`, its texture repeated once per square.
    fn push_rectangle(&mut self, kin: &Kin, low: IVec2, size: IVec2) {
        let Ok(first) = u32::try_from(self.positions.len()) else {
            return;
        };
        let axis = kin.normal.iter().position(|n| *n != 0).unwrap_or(1);
        let (a, b) = across(axis);
        let uvs = kin.uvs.map(|uv| uv.map(f32::from_bits));
        // The texture coordinates at the low corner and their change along
        // each axis across the face, from the square's own corners.
        let uv_at = |far: [bool; 2]| {
            kin.corners
                .iter()
                .position(|c| *c == far)
                .map_or([0.0, 0.0], |c| uvs[c])
        };
        let origin = Vec2::from_array(uv_at([false, false]));
        let along_a = Vec2::from_array(uv_at([true, false])) - origin;
        let along_b = Vec2::from_array(uv_at([false, true])) - origin;
        for far in kin.corners {
            let mut corner = [0.0; 3];
            corner[axis] = kin.plane as f32;
            let span = [
                if far[0] { size.x } else { 0 },
                if far[1] { size.y } else { 0 },
            ];
            corner[a] = (low.x + span[0]) as f32;
            corner[b] = (low.y + span[1]) as f32;
            self.positions.push(corner);
            self.normals.push(kin.normal.map(|n| n as f32));
            let uv = origin + along_a * span[0] as f32 + along_b * span[1] as f32;
            self.uvs.push(uv.to_array());
            if let Some(colour) = kin.colour {
                self.colors.push(colour.map(f32::from_bits));
            }
        }
        self.indices.extend(kin.order.map(|i| first + i));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    #[test]
    fn rectangles_cover_every_square_once() {
        let mut cells: Vec<IVec2> = (0..5)
            .flat_map(|x| (0..3).map(move |y| IVec2::new(x, y)))
            .filter(|c| *c != IVec2::new(2, 1))
            .collect();
        let wanted: std::collections::BTreeSet<(i32, i32)> =
            cells.iter().map(|c| (c.x, c.y)).collect();
        let rects = rectangles(&mut cells);
        let mut covered = std::collections::BTreeSet::new();
        for (low, size) in &rects {
            for dx in 0..size.x {
                for dy in 0..size.y {
                    assert!(covered.insert((low.x + dx, low.y + dy)), "covered twice");
                }
            }
        }
        assert_eq!(covered, wanted);
        assert!(rects.len() < wanted.len(), "squares were joined");
    }
}
