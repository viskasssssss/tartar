use bevy::prelude::*;

#[derive(Component)]
pub struct SceneNode;

#[derive(Component)]
pub struct EditorCamera {
    pub yaw: f32,
    pub pitch: f32,
    pub velocity: Vec3,
    pub move_speed: f32,
    pub damping: f32,
    pub look_sensitivity: f32,
    pub pan_sensitivity: f32,
    pub is_controlling: bool,
    pub saved_cursor_pos: Option<Vec2>,
}

impl Default for EditorCamera {
    fn default() -> Self {
        Self {
            yaw: 0.65,
            pitch: -0.45,
            velocity: Vec3::ZERO,
            move_speed: 6.0,
            damping: 12.0,
            look_sensitivity: 0.003,
            pan_sensitivity: 0.01,
            is_controlling: false,
            saved_cursor_pos: None,
        }
    }
}

impl EditorCamera {
    pub fn rotation(&self) -> Quat {
        Quat::from_euler(EulerRot::YXZ, self.yaw, self.pitch, 0.0)
    }
}
