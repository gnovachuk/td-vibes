//! Click-selection of towers and empty build spots.

use bevy::prelude::*;

use crate::core::cursor::{CursorWorldPos, PointerOverUi};
use crate::core::game_state::GameState;
use crate::core::grid;
use crate::gameplay::level::BuildSpot;
use crate::gameplay::tower::{Tower, TowerKind};

#[derive(Resource, Default, Clone, Copy, PartialEq)]
pub enum Selection {
    #[default]
    None,
    Tower(Entity),
    BuildSpot(Entity),
}

/// The tower kind whose range should be previewed at the selected build spot,
/// written by the radial menu while a build option is hovered and read by the
/// range overlay. A resource (rather than the overlay querying menu entities)
/// keeps gameplay free of UI types.
#[derive(Resource, Default, Clone, Copy, PartialEq)]
pub struct HoverPreview(pub Option<TowerKind>);

pub struct SelectionPlugin;

impl Plugin for SelectionPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Selection>()
            .init_resource::<HoverPreview>()
            .add_systems(Update, select_on_click.run_if(in_state(GameState::Playing)));
    }
}

fn select_on_click(
    mouse: Res<ButtonInput<MouseButton>>,
    cursor: Res<CursorWorldPos>,
    pointer_over_ui: Res<PointerOverUi>,
    towers: Query<(Entity, &Tower)>,
    spots: Query<(Entity, &BuildSpot)>,
    mut selection: ResMut<Selection>,
) {
    if !mouse.just_pressed(MouseButton::Left) {
        return;
    }
    let Some(world_pos) = cursor.0 else { return };
    // Clicks over menus (the upgrade panel, buttons, radial options) must not
    // change the world selection; see `ui::widgets::track_pointer_over_ui`.
    if pointer_over_ui.0 {
        return;
    }
    let cell = grid::world_to_grid(world_pos);

    let clicked_tower = towers
        .iter()
        .find(|(_, tower)| tower.cell == cell)
        .map(|(entity, _)| Selection::Tower(entity));
    let clicked_spot = spots
        .iter()
        .find(|(_, spot)| spot.cell == cell && !spot.occupied)
        .map(|(entity, _)| Selection::BuildSpot(entity));

    // Clicking the already-selected tower toggles its panel closed.
    if clicked_tower.is_some() && clicked_tower == Some(*selection) {
        *selection = Selection::None;
        return;
    }
    *selection = clicked_tower.or(clicked_spot).unwrap_or(Selection::None);
}
