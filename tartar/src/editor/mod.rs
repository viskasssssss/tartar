mod camera;
mod gizmo;
mod layout;
mod markers;
mod outline;
mod picking;
mod scene;
mod selection;
mod state;
mod ui;

use bevy::prelude::*;
use bevy::window::{PresentMode, WindowPlugin};
use bevy_egui::{EguiGlobalSettings, EguiPlugin, EguiPrimaryContextPass};

use self::{layout::setup_tiles_layout, scene::setup_scene_and_viewport};

/// Main editor plugin. Keep system registration here so the update flow is easy to inspect.
pub struct EditorPlugin;

impl Plugin for EditorPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(EguiGlobalSettings {
            auto_create_primary_context: false,
            ..default()
        })
        .init_resource::<selection::SelectedEntity>()
        .init_resource::<selection::HoveredEntity>()
        .init_resource::<selection::PendingViewportPick>()
        .init_resource::<gizmo::GizmoState>()
        .init_resource::<outline::SelectionOutlineState>()
        .add_systems(Startup, (setup_scene_and_viewport, setup_tiles_layout))
        .add_systems(
            Update,
            (
                camera::editor_camera_system,
                picking::update_viewport_interaction,
                markers::draw_scene_markers,
                outline::update_selection_outline,
            )
                .chain(),
        )
        .add_systems(EguiPrimaryContextPass, ui::editor_ui_system);
    }
}

/// Starts the Tartar editor application.
pub fn run() -> AppExit {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Tartar Editor".into(),
                present_mode: PresentMode::AutoNoVsync,
                ..default()
            }),
            ..default()
        }))
        .add_plugins(EguiPlugin::default())
        .add_plugins(EditorPlugin)
        .run()
}
