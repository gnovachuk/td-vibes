//! All player-facing chrome: full-screen menus, the in-run HUD, the world-
//! space build/upgrade menus, and shared widgets.
//!
//! UI reads gameplay resources to display them but never mutates the
//! simulation directly; actions that change a run go through the command
//! messages in `crate::gameplay::run`.

pub mod cursor;
pub mod hud;
pub mod icons;
pub mod radial_menu;
pub mod screens;
pub mod upgrade_panel;
pub mod widgets;
