use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll};
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};

use crate::components::EditorCamera;

use super::state::ViewportState;

/// Editor-style fly camera. RMB rotates and moves; MMB pans; wheel changes speed.
pub(super) fn editor_camera_system(
    time: Res<Time>,
    viewport: Res<ViewportState>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse_motion: Res<AccumulatedMouseMotion>,
    mouse_scroll: Res<AccumulatedMouseScroll>,
    mut window_query: Single<(&mut Window, &mut CursorOptions), With<PrimaryWindow>>,
    mut camera_query: Query<(&mut EditorCamera, &mut Transform)>,
) {
    let Ok((mut camera, mut transform)) = camera_query.single_mut() else {
        return;
    };
    let (window, cursor_options) = &mut *window_query;
    let delta_time = time.delta_secs();

    let right_mouse = mouse_buttons.pressed(MouseButton::Right);
    let middle_mouse = mouse_buttons.pressed(MouseButton::Middle);
    let started_camera_input = mouse_buttons.just_pressed(MouseButton::Right)
        || mouse_buttons.just_pressed(MouseButton::Middle);

    if started_camera_input && viewport.hovered {
        camera.is_controlling = true;
        camera.saved_cursor_pos = window.cursor_position();
        cursor_options.visible = false;
        cursor_options.grab_mode = CursorGrabMode::Locked;
    }

    if camera.is_controlling && !right_mouse && !middle_mouse {
        camera.is_controlling = false;
        cursor_options.visible = true;
        cursor_options.grab_mode = CursorGrabMode::None;
        if let Some(position) = camera.saved_cursor_pos.take() {
            window.set_cursor_position(Some(position));
        }
    }

    if (camera.is_controlling || viewport.hovered) && mouse_scroll.delta.y != 0.0 {
        let speed_factor = 1.0 + mouse_scroll.delta.y * 0.15;
        camera.move_speed = (camera.move_speed * speed_factor).clamp(0.5, 100.0);
    }

    if camera.is_controlling && right_mouse && mouse_motion.delta != Vec2::ZERO {
        camera.yaw -= mouse_motion.delta.x * camera.look_sensitivity;
        camera.pitch = (camera.pitch - mouse_motion.delta.y * camera.look_sensitivity)
            .clamp(-1.54, 1.54);
        transform.rotation = camera.rotation();
    }

    if camera.is_controlling && middle_mouse && mouse_motion.delta != Vec2::ZERO {
        let right = *transform.right();
        let up = *transform.up();
        let pan_speed = camera.move_speed * camera.pan_sensitivity;
        transform.translation -= right * mouse_motion.delta.x * pan_speed;
        transform.translation += up * mouse_motion.delta.y * pan_speed;
    }

    let mut movement = Vec3::ZERO;
    if camera.is_controlling && right_mouse {
        if keys.pressed(KeyCode::KeyW) {
            movement += *transform.forward();
        }
        if keys.pressed(KeyCode::KeyS) {
            movement -= *transform.forward();
        }
        if keys.pressed(KeyCode::KeyD) {
            movement += *transform.right();
        }
        if keys.pressed(KeyCode::KeyA) {
            movement -= *transform.right();
        }
        if keys.pressed(KeyCode::KeyE) {
            movement += Vec3::Y;
        }
        if keys.pressed(KeyCode::KeyQ) {
            movement -= Vec3::Y;
        }
    }

    let shift_pressed = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
    let max_speed = if shift_pressed {
        camera.move_speed * 2.5
    } else {
        camera.move_speed
    };
    let target_velocity = if movement != Vec3::ZERO {
        movement.normalize() * max_speed
    } else {
        Vec3::ZERO
    };

    let blend = 1.0 - (-camera.damping * delta_time).exp();
    camera.velocity = camera.velocity.lerp(target_velocity, blend);
    if camera.velocity.length_squared() > 0.00001 {
        transform.translation += camera.velocity * delta_time;
    } else {
        camera.velocity = Vec3::ZERO;
    }
}
