//! Color palette — see AGENTS.md. Always go through the accessor functions
//! (`palette::tower()`, `palette::background()`, …), never raw hex: they
//! resolve against the active theme, which the player can flip between the
//! light and dark palettes from the pause menu (see `theme.rs`).
//!
//! The dark palette is a hand-tuned twin, not a mechanical inversion: the
//! same muted hue families (warm neutrals, sage, slate teal, dusty coral)
//! shifted to read calmly on a deep warm charcoal board.

use std::sync::atomic::{AtomicBool, Ordering};

use bevy::prelude::*;

/// Every color role in the game. `theme.rs` relies on the two palettes
/// having identical structure to remap already-spawned entities.
pub struct Palette {
    pub background: Color,
    pub grid_line: Color,
    pub path: Color,
    pub build_spot: Color,
    pub tower: Color,
    pub tower_light: Color,
    pub tower_dark: Color,
    pub projectile: Color,
    pub enemy: Color,
    pub enemy_light: Color,
    pub enemy_dark: Color,
    pub ui_text: Color,
    pub money: Color,
    pub panel: Color,
    pub button_hover: Color,
    pub nexus: Color,
    pub nexus_light: Color,
    pub nexus_dark: Color,
    pub water: Color,
    pub water_light: Color,
    pub water_dark: Color,
    pub bush: Color,
    pub grass: Color,
    pub rock: Color,
}

impl Palette {
    /// All roles in a fixed order, for pairing light against dark when
    /// remapping existing entities on a theme switch.
    pub fn roles(&self) -> [Color; 24] {
        [
            self.background,
            self.grid_line,
            self.path,
            self.build_spot,
            self.tower,
            self.tower_light,
            self.tower_dark,
            self.projectile,
            self.enemy,
            self.enemy_light,
            self.enemy_dark,
            self.ui_text,
            self.money,
            self.panel,
            self.button_hover,
            self.nexus,
            self.nexus_light,
            self.nexus_dark,
            self.water,
            self.water_light,
            self.water_dark,
            self.bush,
            self.grass,
            self.rock,
        ]
    }
}

pub const LIGHT: Palette = Palette {
    background: Color::srgb(0.949, 0.941, 0.914),   // #F2F0E9
    grid_line: Color::srgb(0.890, 0.878, 0.839),    // #E3E0D6
    path: Color::srgb(0.847, 0.808, 0.749),         // #D8CEBF
    build_spot: Color::srgb(0.722, 0.769, 0.698),   // #B8C4B2
    tower: Color::srgb(0.431, 0.620, 0.576),        // #6E9E93
    tower_light: Color::srgb(0.518, 0.686, 0.647),  // #84AFA5
    tower_dark: Color::srgb(0.345, 0.498, 0.463),   // #587F76
    projectile: Color::srgb(0.247, 0.239, 0.220),   // #3F3D38
    enemy: Color::srgb(0.788, 0.482, 0.388),        // #C97B63
    enemy_light: Color::srgb(0.851, 0.588, 0.494),  // #D9967E
    enemy_dark: Color::srgb(0.663, 0.388, 0.314),   // #A96350
    ui_text: Color::srgb(0.247, 0.239, 0.220),      // #3F3D38
    money: Color::srgb(0.702, 0.604, 0.400),        // #B39A66
    panel: Color::srgb(0.925, 0.910, 0.871),        // #ECE8DE
    button_hover: Color::srgb(0.369, 0.541, 0.502), // #5E8A80
    nexus: Color::srgb(0.545, 0.584, 0.647),        // #8B95A5
    nexus_light: Color::srgb(0.639, 0.675, 0.733),  // #A3ACBB
    nexus_dark: Color::srgb(0.451, 0.490, 0.561),   // #737D8F
    water: Color::srgb(0.718, 0.796, 0.820),        // #B7CBD1
    water_light: Color::srgb(0.808, 0.867, 0.882),  // #CEDDE1
    water_dark: Color::srgb(0.627, 0.714, 0.745),   // #A0B6BE
    bush: Color::srgb(0.655, 0.725, 0.627),         // #A7B9A0
    grass: Color::srgb(0.835, 0.863, 0.776),        // #D5DCC6
    rock: Color::srgb(0.812, 0.788, 0.737),         // #CFC9BC
};

// Note: `projectile` and `ui_text` are intentionally identical in both
// palettes — the remap in `theme.rs` matches colors by value, so roles that
// share a value must keep sharing one.
pub const DARK: Palette = Palette {
    background: Color::srgb(0.149, 0.145, 0.129),   // #262521
    grid_line: Color::srgb(0.196, 0.188, 0.169),    // #32302B
    path: Color::srgb(0.290, 0.267, 0.231),         // #4A443B
    build_spot: Color::srgb(0.408, 0.478, 0.380),   // #687A61
    tower: Color::srgb(0.475, 0.663, 0.616),        // #79A99D
    tower_light: Color::srgb(0.561, 0.733, 0.686),  // #8FBBAF
    tower_dark: Color::srgb(0.333, 0.518, 0.478),   // #55847A
    projectile: Color::srgb(0.847, 0.835, 0.800),   // #D8D5CC
    enemy: Color::srgb(0.816, 0.518, 0.408),        // #D08468
    enemy_light: Color::srgb(0.878, 0.624, 0.522),  // #E09F85
    enemy_dark: Color::srgb(0.620, 0.365, 0.290),   // #9E5D4A
    ui_text: Color::srgb(0.847, 0.835, 0.800),      // #D8D5CC
    money: Color::srgb(0.788, 0.686, 0.467),        // #C9AF77
    panel: Color::srgb(0.180, 0.173, 0.153),        // #2E2C27
    button_hover: Color::srgb(0.541, 0.710, 0.663), // #8AB5A9
    nexus: Color::srgb(0.588, 0.627, 0.690),        // #96A0B0
    nexus_light: Color::srgb(0.671, 0.706, 0.761),  // #ABB4C2
    nexus_dark: Color::srgb(0.482, 0.518, 0.588),   // #7B8496
    water: Color::srgb(0.290, 0.365, 0.400),        // #4A5D66
    water_light: Color::srgb(0.392, 0.471, 0.498),  // #64787F
    water_dark: Color::srgb(0.227, 0.290, 0.322),   // #3A4A52
    bush: Color::srgb(0.333, 0.396, 0.310),         // #55654F
    grass: Color::srgb(0.243, 0.275, 0.212),        // #3E4636
    rock: Color::srgb(0.310, 0.294, 0.259),         // #4F4B42
};

/// Whether the dark palette is active. A process-wide atomic (rather than a
/// Bevy resource) so the two dozen spawn systems can read colors without
/// each threading a `Res<...>` parameter through; it flips from the theme
/// toggle on the main menu or the pause menu. Dark is the default.
static DARK_MODE: AtomicBool = AtomicBool::new(true);

pub fn is_dark() -> bool {
    DARK_MODE.load(Ordering::Relaxed)
}

pub fn set_dark(dark: bool) {
    DARK_MODE.store(dark, Ordering::Relaxed);
}

pub fn current() -> &'static Palette {
    if is_dark() { &DARK } else { &LIGHT }
}

macro_rules! accessors {
    ($($name:ident),* $(,)?) => {
        $(pub fn $name() -> Color {
            current().$name
        })*
    };
}

accessors!(
    background,
    grid_line,
    path,
    build_spot,
    tower,
    tower_light,
    tower_dark,
    projectile,
    enemy,
    enemy_light,
    enemy_dark,
    ui_text,
    money,
    panel,
    button_hover,
    nexus,
    nexus_light,
    nexus_dark,
    water,
    water_light,
    water_dark,
    bush,
    grass,
    rock,
);
