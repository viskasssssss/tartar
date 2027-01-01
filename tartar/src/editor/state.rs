use bevy::prelude::*;
use bevy_egui::egui;

/// State related to the offscreen 3D render target shown inside egui.
#[derive(Resource)]
pub(super) struct ViewportState {
    pub image: Handle<Image>,
    pub texture_id: Option<egui::TextureId>,
    pub size: UVec2,
    pub hovered: bool,
    pub pointer_uv: Option<Vec2>,
    /// Screen-space cursor position captured on primary-button press.
    pub primary_press_position: Option<Vec2>,
    /// A toolbar or transform-gizmo interaction owns the current press.
    pub primary_press_blocked: bool,
}

impl ViewportState {
    pub fn new(image: Handle<Image>, size: UVec2) -> Self {
        Self {
            image,
            texture_id: None,
            size,
            hovered: false,
            pointer_uv: None,
            primary_press_position: None,
            primary_press_blocked: false,
        }
    }
}
