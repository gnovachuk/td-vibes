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
    /// The slightly darker rim under the road that lifts it off the ground.
    pub path_edge: Color,
    pub build_spot: Color,
    pub tower: Color,
    pub tower_light: Color,
    pub tower_dark: Color,
    /// The Tesla Coil's body: dusty violet, so lightning towers read at a
    /// glance. Other towers stay slate teal.
    pub tesla: Color,
    pub tesla_light: Color,
    pub tesla_dark: Color,
    /// The Frost Spire's body: cold steel blue — colder than the teal
    /// towers, deeper than the frost enemies, so the ice wizard reads as
    /// its own thing at a glance.
    pub icetower: Color,
    pub icetower_light: Color,
    pub icetower_dark: Color,
    pub projectile: Color,
    pub enemy: Color,
    pub enemy_light: Color,
    pub enemy_dark: Color,
    /// Frozen Reach's native enemies (Shardling and its Shard pups): icy
    /// steel blue, so the splitters read as creatures of the cold at a
    /// glance. Kept clearly colder than `water`/`ice` scenery tones.
    pub frost: Color,
    pub frost_light: Color,
    pub frost_dark: Color,
    /// The Neon District's native enemies (Motes and Phase drones): dusty
    /// orchid-magenta — the city's warm accent turned hostile. Distinct
    /// from the coral of common enemies and the violet of Tesla towers.
    pub drone: Color,
    pub drone_light: Color,
    pub drone_dark: Color,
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
    /// Electricity: the Tesla Coil's chain lightning and coil accents.
    pub bolt: Color,
    /// Winter scenery (Frozen Reach): snowfall, drifts, and pine caps.
    pub snow: Color,
    /// Winter scenery: frosted pine trees.
    pub pine: Color,
    /// Tree trunks (bark brown).
    pub trunk: Color,
    /// Winter scenery: the frozen lake's three flat tones.
    pub ice: Color,
    pub ice_light: Color,
    pub ice_dark: Color,
    /// The neon duotone (Neon District): cool cyan accent — canal glow,
    /// scan pulses, sign glass. Muted in the day palettes, vivid at night.
    pub neon_cyan: Color,
    /// The neon duotone's warm counterpart: magenta — billboards, glitch
    /// bands, sign glass.
    pub neon_magenta: Color,
}

impl Palette {
    /// All roles in a fixed order, for pairing light against dark when
    /// remapping existing entities on a theme switch.
    pub fn roles(&self) -> [Color; 46] {
        [
            self.background,
            self.grid_line,
            self.path,
            self.path_edge,
            self.build_spot,
            self.tower,
            self.tower_light,
            self.tower_dark,
            self.tesla,
            self.tesla_light,
            self.tesla_dark,
            self.icetower,
            self.icetower_light,
            self.icetower_dark,
            self.projectile,
            self.enemy,
            self.enemy_light,
            self.enemy_dark,
            self.frost,
            self.frost_light,
            self.frost_dark,
            self.drone,
            self.drone_light,
            self.drone_dark,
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
            self.bolt,
            self.snow,
            self.pine,
            self.trunk,
            self.ice,
            self.ice_light,
            self.ice_dark,
            self.neon_cyan,
            self.neon_magenta,
        ]
    }
}

pub const LIGHT: Palette = Palette {
    background: Color::srgb(0.949, 0.941, 0.914),   // #F2F0E9
    grid_line: Color::srgb(0.890, 0.878, 0.839),    // #E3E0D6
    path: Color::srgb(0.847, 0.808, 0.749),         // #D8CEBF
    path_edge: Color::srgb(0.776, 0.725, 0.647),    // #C6B9A5
    build_spot: Color::srgb(0.722, 0.769, 0.698),   // #B8C4B2
    tower: Color::srgb(0.431, 0.620, 0.576),        // #6E9E93
    tower_light: Color::srgb(0.518, 0.686, 0.647),  // #84AFA5
    tower_dark: Color::srgb(0.345, 0.498, 0.463),   // #587F76
    tesla: Color::srgb(0.545, 0.482, 0.647),        // #8B7BA5
    tesla_light: Color::srgb(0.631, 0.573, 0.725),  // #A192B9
    tesla_dark: Color::srgb(0.435, 0.380, 0.533),   // #6F6188
    icetower: Color::srgb(0.427, 0.576, 0.722),     // #6D93B8
    icetower_light: Color::srgb(0.561, 0.682, 0.796), // #8FAECB
    icetower_dark: Color::srgb(0.329, 0.467, 0.604), // #54779A
    projectile: Color::srgb(0.247, 0.239, 0.220),   // #3F3D38
    enemy: Color::srgb(0.788, 0.482, 0.388),        // #C97B63
    enemy_light: Color::srgb(0.851, 0.588, 0.494),  // #D9967E
    enemy_dark: Color::srgb(0.663, 0.388, 0.314),   // #A96350
    frost: Color::srgb(0.486, 0.651, 0.749),        // #7CA6BF
    frost_light: Color::srgb(0.620, 0.761, 0.839),  // #9EC2D6
    frost_dark: Color::srgb(0.361, 0.498, 0.596),   // #5C7F98
    drone: Color::srgb(0.698, 0.435, 0.624),        // #B26F9F
    drone_light: Color::srgb(0.780, 0.569, 0.722),  // #C791B8
    drone_dark: Color::srgb(0.541, 0.322, 0.475),   // #8A5279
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
    bolt: Color::srgb(0.486, 0.373, 0.627),         // #7C5FA0
    snow: Color::srgb(0.984, 0.980, 0.965),         // #FBFAF6
    pine: Color::srgb(0.490, 0.569, 0.506),         // #7D9181
    trunk: Color::srgb(0.541, 0.455, 0.376),        // #8A7460
    ice: Color::srgb(0.863, 0.906, 0.918),          // #DCE7EA
    ice_light: Color::srgb(0.937, 0.961, 0.965),    // #EFF5F6
    ice_dark: Color::srgb(0.749, 0.824, 0.847),     // #BFD2D8
    neon_cyan: Color::srgb(0.478, 0.722, 0.702),    // #7AB8B3
    neon_magenta: Color::srgb(0.753, 0.561, 0.682), // #C08FAE
};

// Note: `projectile` and `ui_text` are intentionally identical in both
// palettes — the remap in `theme.rs` matches colors by value, so roles that
// share a value must keep sharing one.
pub const DARK: Palette = Palette {
    background: Color::srgb(0.149, 0.145, 0.129),   // #262521
    grid_line: Color::srgb(0.196, 0.188, 0.169),    // #32302B
    path: Color::srgb(0.290, 0.267, 0.231),         // #4A443B
    path_edge: Color::srgb(0.235, 0.216, 0.184),    // #3C372F
    build_spot: Color::srgb(0.408, 0.478, 0.380),   // #687A61
    tower: Color::srgb(0.475, 0.663, 0.616),        // #79A99D
    tower_light: Color::srgb(0.561, 0.733, 0.686),  // #8FBBAF
    tower_dark: Color::srgb(0.333, 0.518, 0.478),   // #55847A
    tesla: Color::srgb(0.584, 0.529, 0.702),        // #9587B3
    tesla_light: Color::srgb(0.675, 0.627, 0.776),  // #ACA0C6
    tesla_dark: Color::srgb(0.455, 0.404, 0.580),   // #746794
    icetower: Color::srgb(0.482, 0.651, 0.788),     // #7BA6C9
    icetower_light: Color::srgb(0.592, 0.737, 0.851), // #97BCD9
    icetower_dark: Color::srgb(0.373, 0.529, 0.659), // #5F87A8
    projectile: Color::srgb(0.847, 0.835, 0.800),   // #D8D5CC
    enemy: Color::srgb(0.816, 0.518, 0.408),        // #D08468
    enemy_light: Color::srgb(0.878, 0.624, 0.522),  // #E09F85
    enemy_dark: Color::srgb(0.620, 0.365, 0.290),   // #9E5D4A
    frost: Color::srgb(0.525, 0.698, 0.804),        // #86B2CD
    frost_light: Color::srgb(0.639, 0.788, 0.871),  // #A3C9DE
    frost_dark: Color::srgb(0.392, 0.529, 0.624),   // #64879F
    drone: Color::srgb(0.757, 0.498, 0.682),        // #C17FAE
    drone_light: Color::srgb(0.839, 0.620, 0.780),  // #D69EC7
    drone_dark: Color::srgb(0.588, 0.345, 0.498),   // #96587F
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
    bolt: Color::srgb(0.725, 0.639, 0.878),         // #B9A3E0
    snow: Color::srgb(0.663, 0.690, 0.722),         // #A9B0B8
    pine: Color::srgb(0.290, 0.357, 0.314),         // #4A5B50
    trunk: Color::srgb(0.361, 0.314, 0.267),        // #5C5044
    ice: Color::srgb(0.337, 0.420, 0.455),          // #566B74
    ice_light: Color::srgb(0.439, 0.522, 0.557),    // #70858E
    ice_dark: Color::srgb(0.259, 0.322, 0.353),     // #42525A
    neon_cyan: Color::srgb(0.435, 0.780, 0.753),    // #6FC7C0
    neon_magenta: Color::srgb(0.780, 0.498, 0.690), // #C77FB0
};

/// The Neon District's own palette (see `LevelDef::neon_night`): a cool
/// blue-black night city instead of the warm charcoal dark theme. Entering
/// the level forces this palette regardless of the player's theme; leaving
/// restores it. Same muted discipline — the "neon" accents are desaturated
/// glass tones, never full saturation — but the value range is stretched so
/// the cyan/magenta glow reads against the near-black streets.
pub const NEON: Palette = Palette {
    background: Color::srgb(0.063, 0.075, 0.094),   // #101318
    grid_line: Color::srgb(0.102, 0.118, 0.149),    // #1A1E26
    path: Color::srgb(0.149, 0.169, 0.212),         // #262B36
    path_edge: Color::srgb(0.114, 0.133, 0.173),    // #1D222C
    build_spot: Color::srgb(0.243, 0.431, 0.416),   // #3E6E6A
    tower: Color::srgb(0.435, 0.702, 0.651),        // #6FB3A6
    tower_light: Color::srgb(0.561, 0.796, 0.741),  // #8FCBBD
    tower_dark: Color::srgb(0.310, 0.541, 0.490),   // #4F8A7D
    tesla: Color::srgb(0.608, 0.522, 0.769),        // #9B85C4
    tesla_light: Color::srgb(0.710, 0.639, 0.851),  // #B5A3D9
    tesla_dark: Color::srgb(0.478, 0.388, 0.624),   // #7A639F
    icetower: Color::srgb(0.435, 0.659, 0.839),     // #6FA8D6
    icetower_light: Color::srgb(0.561, 0.753, 0.902), // #8FC0E6
    icetower_dark: Color::srgb(0.331, 0.518, 0.678), // #5484AD
    projectile: Color::srgb(0.886, 0.894, 0.925),   // #E2E4EC
    enemy: Color::srgb(0.851, 0.467, 0.420),        // #D9776B
    enemy_light: Color::srgb(0.910, 0.604, 0.545),  // #E89A8B
    enemy_dark: Color::srgb(0.659, 0.333, 0.282),   // #A85548
    frost: Color::srgb(0.498, 0.706, 0.824),        // #7FB4D2
    frost_light: Color::srgb(0.627, 0.800, 0.886),  // #A0CCE2
    frost_dark: Color::srgb(0.361, 0.529, 0.635),   // #5C87A2
    // Cooler, more orchid than the billboards' magenta accent, so a drone
    // swarm never reads as scenery.
    drone: Color::srgb(0.784, 0.463, 0.745),        // #C876BE
    drone_light: Color::srgb(0.863, 0.600, 0.824),  // #DC99D2
    drone_dark: Color::srgb(0.588, 0.333, 0.569),   // #965591
    ui_text: Color::srgb(0.855, 0.878, 0.918),      // #DAE0EA
    money: Color::srgb(0.839, 0.702, 0.416),        // #D6B36A
    panel: Color::srgb(0.090, 0.106, 0.133),        // #171B22
    button_hover: Color::srgb(0.510, 0.824, 0.769), // #82D2C4
    nexus: Color::srgb(0.561, 0.651, 0.839),        // #8FA6D6
    nexus_light: Color::srgb(0.682, 0.757, 0.902),  // #AEC1E6
    nexus_dark: Color::srgb(0.427, 0.510, 0.690),   // #6D82B0
    // Water is the canal coolant: near-black teal with a luminous crest.
    water: Color::srgb(0.090, 0.294, 0.322),        // #174B52
    water_light: Color::srgb(0.373, 0.851, 0.824),  // #5FD9D2
    water_dark: Color::srgb(0.051, 0.169, 0.200),   // #0D2B33
    bush: Color::srgb(0.200, 0.322, 0.298),         // #33524C
    grass: Color::srgb(0.125, 0.165, 0.196),        // #202A32 (weeds in cracks)
    rock: Color::srgb(0.227, 0.251, 0.302),         // #3A404D (concrete)
    bolt: Color::srgb(0.788, 0.671, 0.949),         // #C9ABF2
    snow: Color::srgb(0.557, 0.604, 0.675),         // #8E9AAC (rain streaks)
    pine: Color::srgb(0.184, 0.290, 0.267),         // #2F4A44
    trunk: Color::srgb(0.286, 0.263, 0.329),        // #494354
    ice: Color::srgb(0.208, 0.314, 0.369),          // #35505E
    ice_light: Color::srgb(0.322, 0.439, 0.494),    // #52707E
    ice_dark: Color::srgb(0.141, 0.216, 0.259),     // #243742
    neon_cyan: Color::srgb(0.388, 0.878, 0.847),    // #63E0D8
    neon_magenta: Color::srgb(0.839, 0.471, 0.706), // #D678B4
};

/// Whether the dark palette is active. A process-wide atomic (rather than a
/// Bevy resource) so the two dozen spawn systems can read colors without
/// each threading a `Res<...>` parameter through; it flips from the theme
/// toggle on the main menu or the pause menu. Dark is the default.
static DARK_MODE: AtomicBool = AtomicBool::new(true);

/// Whether the Neon District's own palette overrides the player's theme.
/// Set while a `LevelDef` with `neon_night` is loaded (see `gameplay::run`);
/// everything spawned during the level reads NEON through the accessors,
/// and leaving the level restores the chosen theme untouched.
static NEON_MODE: AtomicBool = AtomicBool::new(false);

pub fn is_dark() -> bool {
    DARK_MODE.load(Ordering::Relaxed)
}

pub fn set_dark(dark: bool) {
    DARK_MODE.store(dark, Ordering::Relaxed);
}

pub fn is_neon() -> bool {
    NEON_MODE.load(Ordering::Relaxed)
}

pub fn set_neon(neon: bool) {
    NEON_MODE.store(neon, Ordering::Relaxed);
}

pub fn current() -> &'static Palette {
    if is_neon() {
        &NEON
    } else if is_dark() {
        &DARK
    } else {
        &LIGHT
    }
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
    path_edge,
    build_spot,
    tower,
    tower_light,
    tower_dark,
    tesla,
    tesla_light,
    tesla_dark,
    icetower,
    icetower_light,
    icetower_dark,
    projectile,
    enemy,
    enemy_light,
    enemy_dark,
    frost,
    frost_light,
    frost_dark,
    drone,
    drone_light,
    drone_dark,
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
    bolt,
    snow,
    pine,
    trunk,
    ice,
    ice_light,
    ice_dark,
    neon_cyan,
    neon_magenta,
);
