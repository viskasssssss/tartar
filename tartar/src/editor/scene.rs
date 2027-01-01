use bevy::camera::RenderTarget;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages};
use bevy_egui::PrimaryEguiContext;

use crate::components::{EditorCamera, SceneNode};

use super::outline::{create_outline_material, SelectionOutlineMaterial};
use super::selection::SelectedEntity;
use super::state::ViewportState;

pub(super) fn setup_scene_and_viewport(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // Egui's primary context belongs to the actual window camera, not the
    // offscreen camera used to render the scene viewport.
    commands.spawn((Camera2d, PrimaryEguiContext));

    let initial_size = Extent3d {
        width: 800,
        height: 600,
        depth_or_array_layers: 1,
    };
    let mut image = Image {
        texture_descriptor: TextureDescriptor {
            label: Some("viewport_target"),
            size: initial_size,
            dimension: TextureDimension::D2,
            format: TextureFormat::Bgra8UnormSrgb,
            mip_level_count: 1,
            sample_count: 1,
            usage: TextureUsages::TEXTURE_BINDING
                | TextureUsages::COPY_DST
                | TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        },
        ..default()
    };
    image.resize(initial_size);
    let image_handle = images.add(image);

    commands.insert_resource(SelectionOutlineMaterial(create_outline_material(&mut materials)));

    let cube = commands
        .spawn((
            SceneNode,
            Name::new("Main Cube"),
            Mesh3d(meshes.add(Cuboid::new(1.5, 1.5, 1.5))),
            MeshMaterial3d(materials.add(Color::srgb(0.25, 0.65, 0.95))),
            Transform::default(),
        ))
        .id();

    commands.spawn((
        SceneNode,
        Name::new("Point Light"),
        PointLight::default(),
        Transform::from_xyz(3.0, 4.0, 3.0),
    ));

    commands.insert_resource(SelectedEntity(Some(cube)));

    let mut editor_camera = EditorCamera::default();
    let camera_start = Vec3::new(3.0, 2.5, 4.0);
    let camera_transform = Transform::from_translation(camera_start).looking_at(Vec3::ZERO, Vec3::Y);
    let (yaw, pitch, _) = camera_transform.rotation.to_euler(EulerRot::YXZ);
    editor_camera.yaw = yaw;
    editor_camera.pitch = pitch;

    commands.spawn((
        Name::new("Editor Camera"),
        editor_camera,
        Camera3d::default(),
        // Bevy's immediate-mode Gizmos use this marker to resolve the correct
        // target when more than one camera exists (window + offscreen viewport).
        TransformGizmoCamera,
        Camera {
            order: -1,
            clear_color: ClearColorConfig::Custom(Color::srgb(0.11, 0.11, 0.13)),
            ..default()
        },
        RenderTarget::Image(image_handle.clone().into()),
        camera_transform,
    ));

    commands.insert_resource(ViewportState::new(image_handle, UVec2::new(800, 600)));
}
