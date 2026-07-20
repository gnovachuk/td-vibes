//! In-engine developer tools, drawn with `bevy_egui` (immediate mode) so they
//! stay completely separate from the game's own `ui/` layer.
//!
//! Currently: a live tuner for the camera's post-processing stack (bloom,
//! chromatic aberration, vignette — see `core::camera`). Drag the sliders to
//! see changes instantly, then hit "Log values to console" to print the
//! settings in a form you can paste back into `spawn_camera`.
//!
//! Gated behind the default-on `dev` cargo feature, so a
//! `--no-default-features` release build drops both the tools and the
//! `bevy_egui` dependency entirely.

use bevy::post_process::bloom::Bloom;
use bevy::post_process::effect_stack::{ChromaticAberration, Vignette};
use bevy::prelude::*;
use bevy_egui::{egui, EguiContexts, EguiPlugin, EguiPrimaryContextPass};

/// Whether the dev overlay is currently shown. Toggled with F3.
#[derive(Resource)]
struct DevToolsOpen(bool);

impl Default for DevToolsOpen {
    fn default() -> Self {
        // Visible on launch so it's obvious the tools are available.
        Self(true)
    }
}

pub struct DevToolsPlugin;

impl Plugin for DevToolsPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<EguiPlugin>() {
            app.add_plugins(EguiPlugin::default());
        }
        app.init_resource::<DevToolsOpen>()
            .add_systems(Update, toggle_dev_tools)
            .add_systems(EguiPrimaryContextPass, post_fx_ui);
    }
}

fn toggle_dev_tools(keys: Res<ButtonInput<KeyCode>>, mut open: ResMut<DevToolsOpen>) {
    if keys.just_pressed(KeyCode::F3) {
        open.0 = !open.0;
    }
}

/// The post-processing tuner window. Binds egui sliders straight to the live
/// camera components, so edits apply the same frame with no recompile.
fn post_fx_ui(
    mut contexts: EguiContexts,
    open: Res<DevToolsOpen>,
    mut cam: Query<(&mut Bloom, &mut ChromaticAberration, &mut Vignette)>,
) {
    if !open.0 {
        return;
    }
    let Ok(ctx) = contexts.ctx_mut() else {
        return;
    };
    egui::Window::new("Post-processing  (F3)")
        .default_width(300.0)
        .show(ctx, |ui| {
            let Ok((mut bloom, mut chroma, mut vignette)) = cam.single_mut() else {
                ui.label("No camera with a post-processing stack found.");
                return;
            };

            ui.collapsing("Bloom", |ui| {
                ui.add(egui::Slider::new(&mut bloom.intensity, 0.0..=1.0).text("intensity"));
                ui.add(
                    egui::Slider::new(&mut bloom.low_frequency_boost, 0.0..=1.0)
                        .text("low freq boost"),
                );
                ui.add(
                    egui::Slider::new(&mut bloom.low_frequency_boost_curvature, 0.0..=1.0)
                        .text("lf curvature"),
                );
                ui.add(
                    egui::Slider::new(&mut bloom.high_pass_frequency, 0.0..=1.0)
                        .text("high pass freq"),
                );
                ui.add(
                    egui::Slider::new(&mut bloom.prefilter.threshold, 0.0..=2.0).text("threshold"),
                );
                ui.add(
                    egui::Slider::new(&mut bloom.prefilter.threshold_softness, 0.0..=1.0)
                        .text("threshold softness"),
                );
            });

            ui.collapsing("Chromatic aberration", |ui| {
                ui.add(
                    egui::Slider::new(&mut chroma.intensity, 0.0..=0.05)
                        .text("intensity")
                        .fixed_decimals(4),
                );
                ui.add(egui::Slider::new(&mut chroma.max_samples, 1..=32).text("max samples"));
            });

            ui.collapsing("Vignette", |ui| {
                ui.add(egui::Slider::new(&mut vignette.intensity, 0.0..=1.0).text("intensity"));
                ui.add(egui::Slider::new(&mut vignette.radius, 0.0..=1.5).text("radius"));
                ui.add(egui::Slider::new(&mut vignette.smoothness, 0.0..=3.0).text("smoothness"));
                ui.add(egui::Slider::new(&mut vignette.roundness, 0.0..=1.0).text("roundness"));
                ui.add(
                    egui::Slider::new(&mut vignette.edge_compensation, 0.0..=1.0)
                        .text("edge compensation"),
                );
            });

            ui.separator();
            if ui.button("Log values to console").clicked() {
                info!(
                    "Post FX:\n  \
                     Bloom {{ intensity: {:.3}, low_frequency_boost: {:.3}, \
                     low_frequency_boost_curvature: {:.3}, high_pass_frequency: {:.3}, \
                     prefilter: BloomPrefilter {{ threshold: {:.3}, threshold_softness: {:.3} }}, \
                     ..Bloom::NATURAL }}\n  \
                     ChromaticAberration {{ intensity: {:.4}, max_samples: {}, ..default() }}\n  \
                     Vignette {{ intensity: {:.3}, radius: {:.3}, smoothness: {:.3}, \
                     roundness: {:.3}, edge_compensation: {:.3}, ..default() }}",
                    bloom.intensity,
                    bloom.low_frequency_boost,
                    bloom.low_frequency_boost_curvature,
                    bloom.high_pass_frequency,
                    bloom.prefilter.threshold,
                    bloom.prefilter.threshold_softness,
                    chroma.intensity,
                    chroma.max_samples,
                    vignette.intensity,
                    vignette.radius,
                    vignette.smoothness,
                    vignette.roundness,
                    vignette.edge_compensation,
                );
            }
        });
}
