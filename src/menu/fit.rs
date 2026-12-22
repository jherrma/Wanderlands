//! Draws the interface smaller while a screen is larger than the window, so
//! that its panel is never cut off (`specification/INTERFACE.md`, The look).

use bevy::{prelude::*, window::PrimaryWindow};

/// The room left free at each edge of the window beside a panel
/// (`game-mechanics/INTERFACE.md`, Interface: screens, Panels side by side).
pub(crate) const WINDOW_ROOM: f32 = 16.0;

/// Fits a screen that needs a window of `needs` interface units, while it is
/// open. A screen that uses it goes back with [`full_size`] when it is left.
pub(crate) fn fit_window(
    needs: Vec2,
) -> impl Fn(Query<&Window, With<PrimaryWindow>>, Option<ResMut<UiScale>>) {
    move |windows, scale| {
        let (Ok(window), Some(mut scale)) = (windows.single(), scale) else {
            return;
        };
        let fits = (window.size() / needs).min_element().min(1.0);
        if fits > 0.0 && scale.0 != fits {
            scale.0 = fits;
        }
    }
}

/// Draws the interface at full size again.
pub(crate) fn full_size(scale: Option<ResMut<UiScale>>) {
    if let Some(mut scale) = scale {
        scale.0 = 1.0;
    }
}
