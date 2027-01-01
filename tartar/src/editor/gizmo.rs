use bevy::prelude::*;
use bevy_egui::egui;
use transform_gizmo_egui::{EnumSet, Gizmo, GizmoMode, GizmoOrientation};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) enum GizmoTool {
    #[default]
    Move,
    Rotate,
    Scale,
    All,
}

impl GizmoTool {
    pub fn modes(self) -> EnumSet<GizmoMode> {
        match self {
            Self::Move => GizmoMode::all_translate(),
            Self::Rotate => GizmoMode::all_rotate(),
            Self::Scale => GizmoMode::all_scale(),
            Self::All => GizmoMode::all(),
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Move => "Q",
            Self::Rotate => "W",
            Self::Scale => "E",
            Self::All => "R",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Move => "Move",
            Self::Rotate => "Rotate",
            Self::Scale => "Scale",
            Self::All => "All",
        }
    }

    pub fn from_key(key: egui::Key) -> Option<Self> {
        match key {
            egui::Key::Q => Some(Self::Move),
            egui::Key::W => Some(Self::Rotate),
            egui::Key::E => Some(Self::Scale),
            egui::Key::R => Some(Self::All),
            _ => None,
        }
    }

    pub const ALL: [Self; 4] = [Self::Move, Self::Rotate, Self::Scale, Self::All];
}

#[derive(Resource)]
pub(super) struct GizmoState {
    pub gizmo: Gizmo,
    pub tool: GizmoTool,
    pub orientation: GizmoOrientation,
}

impl Default for GizmoState {
    fn default() -> Self {
        Self {
            gizmo: Gizmo::default(),
            tool: GizmoTool::Move,
            orientation: GizmoOrientation::Global,
        }
    }
}

/// Bevy and transform_gizmo_egui can depend on different glam versions.
/// Copying the column-major values avoids trying to convert between crate types.
pub(super) fn to_gizmo_matrix(matrix: Mat4) -> transform_gizmo_egui::math::DMat4 {
    let columns = matrix.to_cols_array().map(f64::from);
    transform_gizmo_egui::math::DMat4::from_cols_array(&columns)
}
