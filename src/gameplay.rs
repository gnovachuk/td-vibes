//! The simulation: everything that happens on the board, with no UI. Screens,
//! HUD, and menus live in `crate::ui` and talk to gameplay by reading its
//! resources and sending the command messages in [`run`].

pub mod cannon;
pub mod coins;
pub mod economy;
pub mod enemy;
pub mod level;
pub mod music;
pub mod nexus;
pub mod projectile;
pub mod range_overlay;
pub mod run;
pub mod scenery;
pub mod selection;
pub mod shadows;
pub mod tower;
pub mod waves;
