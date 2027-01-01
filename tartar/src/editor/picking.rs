use bevy::camera::primitives::MeshAabb;
use bevy::mesh::PrimitiveTopology;
use bevy::prelude::*;

use crate::components::{EditorCamera, SceneNode};

use super::selection::{HoveredEntity, PendingViewportPick, SelectedEntity};
use super::state::ViewportState;

/// Updates hover state continuously and applies queued viewport clicks.
/// Meshes use exact triangle tests; non-mesh scene nodes use billboard-circle
/// markers. The nearest visible hit wins.
pub(super) fn update_viewport_interaction(
    mut pending_pick: ResMut<PendingViewportPick>,
    mut selected: ResMut<SelectedEntity>,
    mut hovered: ResMut<HoveredEntity>,
    viewport: Res<ViewportState>,
    camera_query: Query<(&Camera, &GlobalTransform), With<EditorCamera>>,
    meshes: Res<Assets<Mesh>>,
    mesh_nodes: Query<
        (Entity, &Mesh3d, &GlobalTransform, Option<&ViewVisibility>),
        With<SceneNode>,
    >,
    marker_nodes: Query<
        (Entity, &GlobalTransform, Option<&ViewVisibility>),
        (With<SceneNode>, Without<Mesh3d>),
    >,
) {
    let click_uv = pending_pick.0.take();
    let Some(viewport_uv) = click_uv.or(viewport.pointer_uv) else {
        hovered.0 = None;
        return;
    };

    let Ok((camera, camera_transform)) = camera_query.single() else {
        hovered.0 = None;
        if click_uv.is_some() {
            selected.0 = None;
        }
        return;
    };
    let Some(viewport_size) = camera.logical_viewport_size() else {
        hovered.0 = None;
        if click_uv.is_some() {
            selected.0 = None;
        }
        return;
    };

    let viewport_position = viewport_uv * viewport_size;
    let Ok(ray) = camera.viewport_to_world(camera_transform, viewport_position) else {
        hovered.0 = None;
        if click_uv.is_some() {
            selected.0 = None;
        }
        return;
    };

    let camera_rotation = camera_transform.to_matrix().to_scale_rotation_translation().1;
    let mut closest_hit: Option<(Entity, f32)> = None;

    for (entity, mesh_handle, global_transform, visibility) in &mesh_nodes {
        if visibility.is_some_and(|visibility| !visibility.get()) {
            continue;
        }

        let Some(mesh) = meshes.get(&mesh_handle.0) else {
            continue;
        };

        let local_to_world = global_transform.to_matrix();
        let determinant = local_to_world.determinant();
        if !determinant.is_finite() || determinant.abs() < 1.0e-8 {
            continue;
        }

        let world_to_local = local_to_world.inverse();
        let local_origin = world_to_local.transform_point3(ray.origin);
        let local_direction = world_to_local.transform_vector3(*ray.direction);

        // AABB is only a broad-phase rejection test. The final result comes
        // from actual triangles, so empty areas inside a bounding box do not hit.
        if let Some(aabb) = mesh.get_aabb() {
            let aabb_min: Vec3 = aabb.min().into();
            let aabb_max: Vec3 = aabb.max().into();
            if ray_aabb_intersection(local_origin, local_direction, aabb_min, aabb_max)
                .is_none()
            {
                continue;
            }
        }

        let Some(distance) = ray_mesh_intersection(mesh, local_origin, local_direction) else {
            continue;
        };

        update_closest_hit(&mut closest_hit, entity, distance);
    }

    // Non-renderable SceneNodes (lights, empty objects, helpers, etc.) receive
    // a camera-facing circle. Picking tests the same billboard plane and radius.
    for (entity, global_transform, visibility) in &marker_nodes {
        if visibility.is_some_and(|visibility| !visibility.get()) {
            continue;
        }

        let center = global_transform.translation();
        let radius = marker_radius(center.distance(camera_transform.translation()));
        let Some(distance) = ray_billboard_circle_intersection(
            &ray,
            center,
            camera_rotation,
            radius,
        ) else {
            continue;
        };

        update_closest_hit(&mut closest_hit, entity, distance);
    }

    let hit_entity = closest_hit.map(|(entity, _)| entity);
    hovered.0 = hit_entity;

    // Assign even on a miss: an empty-space click must always clear selection.
    if click_uv.is_some() {
        selected.0 = hit_entity;
    }
}

fn update_closest_hit(closest: &mut Option<(Entity, f32)>, entity: Entity, distance: f32) {
    if distance.is_finite()
        && distance >= 0.0
        && closest.map_or(true, |(_, best_distance)| distance < best_distance)
    {
        *closest = Some((entity, distance));
    }
}

/// The marker radius is proportional to camera distance, keeping the helper
/// at a nearly constant screen size while zooming in and out.
pub(super) fn marker_radius(distance: f32) -> f32 {
    (distance * 0.035).max(0.06)
}

fn ray_billboard_circle_intersection(
    ray: &Ray3d,
    center: Vec3,
    billboard_rotation: Quat,
    radius: f32,
) -> Option<f32> {
    let normal = billboard_rotation * Vec3::Z;
    let direction = *ray.direction;
    let denominator = direction.dot(normal);
    if denominator.abs() < 1.0e-6 {
        return None;
    }

    let distance = (center - ray.origin).dot(normal) / denominator;
    if distance < 0.0 {
        return None;
    }

    let hit_position = ray.origin + direction * distance;
    (hit_position.distance(center) <= radius).then_some(distance)
}

/// Intersects a ray with the triangle data stored in a Bevy mesh.
/// Supports indexed and non-indexed TriangleList and TriangleStrip meshes.
fn ray_mesh_intersection(mesh: &Mesh, origin: Vec3, direction: Vec3) -> Option<f32> {
    let positions = mesh
        .attribute(Mesh::ATTRIBUTE_POSITION)?
        .as_float3()?;
    let topology = mesh.primitive_topology();
    if !topology.is_triangles() || positions.len() < 3 {
        return None;
    }

    let indices: Vec<usize> = mesh
        .indices()
        .map(|indices| indices.iter().collect())
        .unwrap_or_else(|| (0..positions.len()).collect());

    let mut closest: Option<f32> = None;

    match topology {
        PrimitiveTopology::TriangleList => {
            for triangle in indices.chunks_exact(3) {
                test_triangle(
                    positions,
                    origin,
                    direction,
                    triangle[0],
                    triangle[1],
                    triangle[2],
                    &mut closest,
                );
            }
        }
        PrimitiveTopology::TriangleStrip => {
            for triangle_index in 0..indices.len().saturating_sub(2) {
                let a = indices[triangle_index];
                let b = indices[triangle_index + 1];
                let c = indices[triangle_index + 2];
                let (a, b) = if triangle_index % 2 == 0 { (a, b) } else { (b, a) };
                test_triangle(
                    positions,
                    origin,
                    direction,
                    a,
                    b,
                    c,
                    &mut closest,
                );
            }
        }
        _ => return None,
    }

    closest
}

fn test_triangle(
    positions: &[[f32; 3]],
    origin: Vec3,
    direction: Vec3,
    i0: usize,
    i1: usize,
    i2: usize,
    closest: &mut Option<f32>,
) {
    let (Some(p0), Some(p1), Some(p2)) = (
        positions.get(i0),
        positions.get(i1),
        positions.get(i2),
    ) else {
        return;
    };

    let p0 = Vec3::from_array(*p0);
    let p1 = Vec3::from_array(*p1);
    let p2 = Vec3::from_array(*p2);

    if let Some(distance) = ray_triangle_intersection(origin, direction, p0, p1, p2) {
        if distance >= 0.0 && closest.map_or(true, |best| distance < best) {
            *closest = Some(distance);
        }
    }
}

/// Double-sided Möller–Trumbore ray/triangle intersection.
fn ray_triangle_intersection(
    origin: Vec3,
    direction: Vec3,
    a: Vec3,
    b: Vec3,
    c: Vec3,
) -> Option<f32> {
    let edge_1 = b - a;
    let edge_2 = c - a;
    let p = direction.cross(edge_2);
    let determinant = edge_1.dot(p);

    if determinant.abs() < 1.0e-8 {
        return None;
    }

    let inverse_determinant = determinant.recip();
    let from_a = origin - a;
    let u = from_a.dot(p) * inverse_determinant;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }

    let q = from_a.cross(edge_1);
    let v = direction.dot(q) * inverse_determinant;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }

    let distance = edge_2.dot(q) * inverse_determinant;
    (distance >= 0.0).then_some(distance)
}

/// Slab-based ray/AABB test used only to reject meshes before triangle testing.
fn ray_aabb_intersection(
    origin: Vec3,
    direction: Vec3,
    min: Vec3,
    max: Vec3,
) -> Option<f32> {
    let mut t_min = 0.0_f32;
    let mut t_max = f32::INFINITY;

    for axis in 0..3 {
        let ray_origin = origin[axis];
        let ray_direction = direction[axis];
        let slab_min = min[axis];
        let slab_max = max[axis];

        if ray_direction.abs() <= f32::EPSILON {
            if ray_origin < slab_min || ray_origin > slab_max {
                return None;
            }
            continue;
        }

        let inverse_direction = ray_direction.recip();
        let mut t1 = (slab_min - ray_origin) * inverse_direction;
        let mut t2 = (slab_max - ray_origin) * inverse_direction;
        if t1 > t2 {
            std::mem::swap(&mut t1, &mut t2);
        }

        t_min = t_min.max(t1);
        t_max = t_max.min(t2);
        if t_max < t_min {
            return None;
        }
    }

    (t_max >= 0.0).then_some(t_min.max(0.0))
}

#[cfg(test)]
mod tests {
    use super::{marker_radius, ray_billboard_circle_intersection, ray_triangle_intersection};
    use bevy::prelude::*;

    #[test]
    fn ray_hits_triangle_in_front_of_it() {
        let hit = ray_triangle_intersection(
            Vec3::new(0.0, 0.0, 2.0),
            Vec3::NEG_Z,
            Vec3::new(-1.0, -1.0, 0.0),
            Vec3::new(1.0, -1.0, 0.0),
            Vec3::new(0.0, 1.0, 0.0),
        );
        assert_eq!(hit, Some(2.0));
    }

    #[test]
    fn ray_misses_triangle_outside_its_edges() {
        let hit = ray_triangle_intersection(
            Vec3::new(2.0, 2.0, 2.0),
            Vec3::NEG_Z,
            Vec3::new(-1.0, -1.0, 0.0),
            Vec3::new(1.0, -1.0, 0.0),
            Vec3::new(0.0, 1.0, 0.0),
        );
        assert!(hit.is_none());
    }

    #[test]
    fn ray_triangle_intersection_is_double_sided() {
        let hit = ray_triangle_intersection(
            Vec3::new(0.0, 0.0, -2.0),
            Vec3::Z,
            Vec3::new(-1.0, -1.0, 0.0),
            Vec3::new(1.0, -1.0, 0.0),
            Vec3::new(0.0, 1.0, 0.0),
        );
        assert_eq!(hit, Some(2.0));
    }

    #[test]
    fn marker_radius_scales_with_camera_distance() {
        assert_eq!(marker_radius(1.0), 0.06);
        assert!((marker_radius(10.0) - 0.35).abs() < 1.0e-6);
        assert!((marker_radius(100.0) - 3.5).abs() < 1.0e-6);
    }

    #[test]
    fn ray_hits_camera_facing_marker_circle() {
        let ray = Ray3d::new(Vec3::new(0.0, 0.0, 3.0), Dir3::new(Vec3::NEG_Z).unwrap());
        let hit = ray_billboard_circle_intersection(&ray, Vec3::ZERO, Quat::IDENTITY, 0.5);
        assert_eq!(hit, Some(3.0));
    }

    #[test]
    fn ray_misses_marker_outside_its_radius() {
        let ray = Ray3d::new(Vec3::new(1.0, 0.0, 3.0), Dir3::new(Vec3::NEG_Z).unwrap());
        let hit = ray_billboard_circle_intersection(&ray, Vec3::ZERO, Quat::IDENTITY, 0.5);
        assert!(hit.is_none());
    }
}
