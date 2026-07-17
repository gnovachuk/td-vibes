//! Click-selection of towers and empty build spots.

use bevy::prelude::*;

use crate::cursor::CursorWorldPos;
use crate::game_state::GameState;
use crate::grid;
use crate::level::BuildSpot;
use crate::radial_menu::{RadialOption, OPTION_RADIUS};
use crate::tower::Tower;

#[derive(Resource, Default, Clone, Copy, PartialEq)]
pub enum Selection {
    #[default]
    None,
    Tower(Entity),
    BuildSpot(Entity),
}

pub struct SelectionPlugin;

impl Plugin for SelectionPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Selection>().add_systems(
            Update,
            select_on_click.run_if(in_state(GameState::Playing)),
        );
    }
}

fn select_on_click(
    mouse: Res<ButtonInput<MouseButton>>,
    cursor: Res<CursorWorldPos>,
    ui_nodes: Query<&Interaction>,
    menu_options: Query<(&GlobalTransform, &Transform), With<RadialOption>>,
    towers: Query<(Entity, &Tower)>,
    spots: Query<(Entity, &BuildSpot)>,
    mut selection: ResMut<Selection>,
) {
    if !mouse.just_pressed(MouseButton::Left) {
        return;
    }
    let Some(world_pos) = cursor.0 else { return };
    // Clicks on UI (panels, buttons) must not change the world selection.
    if ui_nodes.iter().any(|i| *i != Interaction::None) {
        return;
    }
    // Clicks on radial menu options are handled by the menu itself.
    if menu_options.iter().any(|(global_transform, transform)| {
        let center = global_transform.translation().truncate();
        world_pos.distance(center) <= OPTION_RADIUS * transform.scale.x.max(1.0)
    }) {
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

    *selection = clicked_tower.or(clicked_spot).unwrap_or(Selection::None);
}
