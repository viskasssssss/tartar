use bevy::prelude::*;
use bevy::render::render_resource::Face;

use crate::components::SceneNode;

use super::selection::SelectedEntity;

pub(super) const OUTLINE_SCALE: f32 = 1.035;

#[derive(Resource, Clone)]
pub(super) struct SelectionOutlineMaterial(pub Handle<StandardMaterial>);

#[derive(Resource, Default)]
pub(super) struct SelectionOutlineState {
    source: Option<Entity>,
    outline: Option<Entity>,
}

#[derive(Component)]
pub(super) struct SelectionOutline;

pub(super) fn create_outline_material(materials: &mut Assets<StandardMaterial>) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.42, 0.05),
        unlit: true,
        cull_mode: Some(Face::Front),
        ..default()
    })
}

/// Rebuild the inverted-hull shell only when selection changes, then keep it
/// synchronized with the selected entity's propagated world transform.
pub(super) fn update_selection_outline(
    mut commands: Commands,
    selected: Res<SelectedEntity>,
    mut state: ResMut<SelectionOutlineState>,
    nodes: Query<(&Mesh3d, &GlobalTransform), With<SceneNode>>,
    mut outline_transforms: Query<&mut Transform, With<SelectionOutline>>,
    outline_material: Res<SelectionOutlineMaterial>,
) {
    let next_source = selected.0.filter(|entity| nodes.get(*entity).is_ok());

    if next_source != state.source {
        if let Some(outline_entity) = state.outline.take() {
            commands.entity(outline_entity).despawn();
        }

        state.source = next_source;
        if let Some(source_entity) = next_source {
            if let Ok((mesh, global_transform)) = nodes.get(source_entity) {
                let mut transform = Transform::from_matrix(global_transform.to_matrix());
                transform.scale *= OUTLINE_SCALE;

                state.outline = Some(
                    commands
                        .spawn((
                            Mesh3d(mesh.0.clone()),
                            MeshMaterial3d(outline_material.0.clone()),
                            transform,
                            SelectionOutline,
                        ))
                        .id(),
                );
            } else {
                state.source = None;
            }
        }
    }

    if let (Some(source_entity), Some(outline_entity)) = (state.source, state.outline) {
        if let (Ok((_, source_transform)), Ok(mut outline_transform)) = (
            nodes.get(source_entity),
            outline_transforms.get_mut(outline_entity),
        ) {
            let mut transform = Transform::from_matrix(source_transform.to_matrix());
            transform.scale *= OUTLINE_SCALE;
            *outline_transform = transform;
        }
    }
}
