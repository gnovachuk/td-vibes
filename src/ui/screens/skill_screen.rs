//! The Skyrim-style skill screen: one constellation per tower plus the
//! General one, laid out on a horizontal strip of world-space pages that
//! snap-scrolls one constellation at a time (wheel, arrow keys, or the side
//! arrows). Nodes are flat circles joined by thin lines; hovering shows an
//! info card, clicking buys.
//!
//! This screen is the hub between runs: victories land here, and Play (or
//! Space) continues to the level select. Split by concern:
//!
//! - [`tree`] — the world-space constellation strip and the hover card.
//! - [`overlay`] — the screen-space chrome (points, arrows, dots, Play).
//! - [`input`] — scrolling, hovering, buying, and leaving the screen.

mod input;
mod overlay;
mod tree;

use bevy::prelude::*;

use crate::core::game_state::GameState;
use crate::core::textures::CircleTexture;
use crate::meta::skills::Skills;

/// World-unit gap between constellation centers; wider than the camera's
/// guaranteed 1280 view so neighboring pages stay offscreen.
const PAGE_SPACING: f32 = 1500.0;
const NODE_RADIUS: f32 = 16.0;

/// Which constellation the strip is snapped (or snapping) to. Persists
/// across visits so the screen reopens where the player left it.
#[derive(Resource, Default)]
struct Page(usize);

pub struct SkillScreenPlugin;

impl Plugin for SkillScreenPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Page>()
            .add_systems(OnEnter(GameState::Skills), spawn_screen)
            .add_systems(OnExit(GameState::Skills), despawn_screen)
            .add_systems(
                Update,
                (
                    input::scroll_input,
                    input::animate_scroll,
                    input::hover_nodes,
                    input::buy_nodes,
                    tree::sync_node_card,
                    overlay::update_points_label,
                    overlay::update_page_dots,
                    input::handle_play,
                    input::handle_escape,
                )
                    .chain()
                    .run_if(in_state(GameState::Skills)),
            );
    }
}

fn spawn_screen(
    mut commands: Commands,
    circle: Res<CircleTexture>,
    skills: Res<Skills>,
    page: Res<Page>,
) {
    tree::spawn_tree(
        &mut commands,
        &circle,
        &skills,
        -(page.0 as f32) * PAGE_SPACING,
    );
    overlay::spawn_ui(&mut commands, &skills, page.0);
}

/// Everything the screen spawns: the world-space strip, the UI overlay, and
/// any open info card.
type ScreenEntity = Or<(
    With<tree::TreeRoot>,
    With<overlay::SkillUi>,
    With<tree::NodeCard>,
)>;

fn despawn_screen(mut commands: Commands, roots: Query<Entity, ScreenEntity>) {
    for entity in &roots {
        commands.entity(entity).despawn();
    }
}
