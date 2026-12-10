//! A creature's body: where it stands and the box it fills.

use bevy::prelude::*;

/// The box a creature fills, from its lowest corner to its highest.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CreatureBox {
    pub min: Vec3,
    pub max: Vec3,
}

/// A creature's body: an upright box standing on its feet.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct CreatureBody {
    /// The centre of the bottom of the box.
    pub feet: Vec3,
    /// The width of the box, the same in both directions across the ground.
    pub width: f32,
    /// The height of the box.
    pub height: f32,
}

impl CreatureBody {
    /// The box the body fills.
    pub fn creature_box(&self) -> CreatureBox {
        let half = Vec3::new(self.width / 2.0, 0.0, self.width / 2.0);
        CreatureBox {
            min: self.feet - half,
            max: self.feet + half + Vec3::Y * self.height,
        }
    }

    /// The centre of the box the body fills.
    pub fn centre(&self) -> Vec3 {
        self.feet + Vec3::Y * (self.height / 2.0)
    }
}

#[cfg(test)]
mod tests {
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    use super::*;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    #[test]
    fn the_box_stands_on_the_feet_and_is_as_wide_and_high_as_the_body() {
        let body = CreatureBody {
            feet: Vec3::new(3.5, 65.0, -2.0),
            width: 0.8,
            height: 1.25,
        };
        let area = body.creature_box();
        let size = area.max - area.min;
        assert!((size - Vec3::new(0.8, 1.25, 0.8)).abs().max_element() < 1.0e-5);
        assert_eq!(
            area.min.y, body.feet.y,
            "the bottom of the box is at the feet"
        );
        let bottom_centre = Vec3::new(
            (area.min.x + area.max.x) / 2.0,
            area.min.y,
            (area.min.z + area.max.z) / 2.0,
        );
        assert!((bottom_centre - body.feet).abs().max_element() < 1.0e-5);
    }
}
