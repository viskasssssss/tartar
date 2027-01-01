use bevy::prelude::*;

use crate::components::{EditorCamera, SceneNode};

use super::picking::marker_radius;
use super::selection::{HoveredEntity, SelectedEntity};

/// Draws camera-facing editor handles for scene entities without a render mesh.
pub(super) fn draw_scene_markers(
    mut gizmos: Gizmos,
    camera_query: Query<&GlobalTransform, With<EditorCamera>>,
    marker_nodes: Query<
        (Entity, &GlobalTransform, Option<&ViewVisibility>),
        (With<SceneNode>, Without<Mesh3d>),
    >,
    hovered: Res<HoveredEntity>,
    selected: Res<SelectedEntity>,
) {
    let Ok(camera_transform) = camera_query.single() else {
        return;
    };

    // A billboard circle uses the camera's rotation, so its face remains visible
    // while orbiting around the scene.
    let camera_rotation = camera_transform.to_matrix().to_scale_rotation_translation().1;

    for (entity, global_transform, visibility) in &marker_nodes {
        if visibility.is_some_and(|visibility| !visibility.get()) {
            continue;
        }

        let center = global_transform.translation();
        let radius = marker_radius(center.distance(camera_transform.translation()));
        let is_selected = selected.0 == Some(entity);
        let is_hovered = hovered.0 == Some(entity);
        let is_highlighted = is_selected || is_hovered;

        let base_color = if is_selected {
            Color::srgba(1.0, 0.48, 0.12, 0.9)
        } else if is_hovered {
            Color::srgba(0.35, 0.85, 1.0, 0.95)
        } else {
            Color::srgba(0.55, 0.78, 1.0, 0.48)
        };

        let isometry = Isometry3d::new(center, camera_rotation);

        if is_highlighted {
            let halo_color = if is_selected {
                Color::srgba(1.0, 0.48, 0.12, 0.24)
            } else {
                Color::srgba(0.35, 0.85, 1.0, 0.24)
            };
            gizmos
                .circle(isometry, radius * 1.28, halo_color)
                .resolution(40);
        }

        gizmos
            .circle(isometry, radius, base_color)
            .resolution(32);

        // A small center mark makes point-like entities easier to identify.
        gizmos.sphere(
            Isometry3d::new(center, camera_rotation),
            radius * 0.09,
            Color::srgba(1.0, 1.0, 1.0, if is_highlighted { 0.95 } else { 0.65 }),
        );
    }
}
