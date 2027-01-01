use bevy::prelude::*;
use bevy::render::render_resource::Extent3d;
use bevy_egui::{EguiContexts, EguiTextureHandle, egui};
use egui_tiles::{Behavior, TileId, Tiles, UiResponse};
use transform_gizmo_egui::{GizmoConfig, GizmoExt, GizmoOrientation};

use crate::components::{EditorCamera, SceneNode};

use super::gizmo::{to_gizmo_matrix, GizmoState, GizmoTool};
use super::layout::{create_default_tree, EditorTab, EditorTreeState};
use super::selection::{PendingViewportPick, SelectedEntity};
use super::state::ViewportState;

struct CameraViewData {
    view_matrix: Mat4,
    projection_matrix: Mat4,
    is_controlling: bool,
}

struct EditorTilesBehavior<'a> {
    viewport: &'a mut ViewportState,
    images: &'a mut Assets<Image>,
    selected_entity: &'a mut Option<Entity>,
    pending_pick: &'a mut Option<Vec2>,
    entities: &'a [(Entity, String)],
    selected_components: Option<(Option<Mut<'a, Name>>, Option<Mut<'a, Transform>>)>,
    gizmo_state: &'a mut GizmoState,
    camera_data: Option<CameraViewData>,
}

impl EditorTilesBehavior<'_> {
    fn viewport_ui(&mut self, ui: &mut egui::Ui) {
        let available_size = ui.available_size();
        let width = available_size.x.max(1.0) as u32;
        let height = available_size.y.max(1.0) as u32;
        let new_size = UVec2::new(width, height);

        // Avoid resizing the render target while a pointer gesture is active.
        let pointer_down = ui.input(|input| input.pointer.any_down());
        if new_size != self.viewport.size && !pointer_down {
            if let Some(mut image) = self.images.get_mut(&self.viewport.image) {
                image.resize(Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                });
                self.viewport.size = new_size;
            }
        }

        let Some(texture_id) = self.viewport.texture_id else {
            self.viewport.hovered = false;
            self.viewport.pointer_uv = None;
            return;
        };

        // This widget displays the image. Pointer presses are tracked from raw
        // egui input below because GizmoExt creates a later interaction widget
        // over the cursor and can otherwise steal the image's clicked response.
        let response = ui.add(egui::Image::new(
            egui::load::SizedTexture::new(texture_id, available_size),
        ));
        let viewport_rect = response.rect;

        let pointer_position = ui.input(|input| input.pointer.interact_pos());
        self.viewport.hovered = pointer_position
            .is_some_and(|position| viewport_rect.contains(position));
        self.viewport.pointer_uv = pointer_position
            .filter(|position| viewport_rect.contains(*position))
            .map(|position| {
                let local = position - viewport_rect.min;
                let size = viewport_rect.size().max(egui::Vec2::splat(1.0));
                let uv = local / size;
                Vec2::new(uv.x, uv.y)
            });

        let camera_is_controlling = self
            .camera_data
            .as_ref()
            .is_some_and(|camera| camera.is_controlling);

        if !ui.ctx().egui_wants_keyboard_input() && !camera_is_controlling {
            ui.input(|input| {
                for key in [egui::Key::Q, egui::Key::W, egui::Key::E, egui::Key::R] {
                    if input.key_pressed(key) {
                        if let Some(tool) = GizmoTool::from_key(key) {
                            self.gizmo_state.tool = tool;
                        }
                    }
                }
            });
        }

        let gizmo_interacted = self.draw_gizmo(ui, viewport_rect);
        let toolbar_rect = self.draw_gizmo_toolbar(ui, viewport_rect);

        // Track press and release explicitly instead of relying on the image
        // widget's clicked state. That state can be intercepted by the gizmo's
        // foreground interaction widget, causing intermittent missed deselects.
        let (primary_pressed, primary_down, primary_released, pointer_position) =
            ui.input(|input| {
                (
                    input.pointer.button_pressed(egui::PointerButton::Primary),
                    input.pointer.button_down(egui::PointerButton::Primary),
                    input.pointer.button_released(egui::PointerButton::Primary),
                    input.pointer.interact_pos(),
                )
            });

        if primary_pressed {
            let press_position = pointer_position
                .filter(|position| viewport_rect.contains(*position));
            self.viewport.primary_press_position = press_position.map(|position| {
                Vec2::new(position.x, position.y)
            });
            self.viewport.primary_press_blocked = press_position.is_some_and(|position| {
                toolbar_rect.contains(position) || gizmo_interacted
            });
        } else if gizmo_interacted && self.viewport.primary_press_position.is_some() {
            self.viewport.primary_press_blocked = true;
        }

        if primary_released {
            let press_position = self.viewport.primary_press_position.take();
            let blocked = std::mem::replace(&mut self.viewport.primary_press_blocked, false)
                || gizmo_interacted;

            if let (Some(start), Some(end)) = (press_position, pointer_position) {
                let end_bevy = Vec2::new(end.x, end.y);
                let is_click = start.distance_squared(end_bevy) <= 16.0;
                if !blocked && is_click && viewport_rect.contains(end) && !camera_is_controlling {
                    let local = end - viewport_rect.min;
                    let size = viewport_rect.size().max(egui::Vec2::splat(1.0));
                    let uv = local / size;
                    *self.pending_pick = Some(Vec2::new(uv.x, uv.y));
                }
            }
            self.viewport.primary_press_blocked = false;
        } else if !primary_down && !primary_pressed {
            // Recover cleanly if a release event was lost (for example, focus
            // changed while the button was held).
            self.viewport.primary_press_position = None;
            self.viewport.primary_press_blocked = false;
        }
    }

    fn draw_gizmo(&mut self, ui: &mut egui::Ui, viewport_rect: egui::Rect) -> bool {
        let (Some(camera), Some((_, Some(transform)))) =
            (&self.camera_data, &mut self.selected_components)
        else {
            return false;
        };

        self.gizmo_state.gizmo.update_config(GizmoConfig {
            view_matrix: to_gizmo_matrix(camera.view_matrix).into(),
            projection_matrix: to_gizmo_matrix(camera.projection_matrix).into(),
            viewport: viewport_rect,
            modes: self.gizmo_state.tool.modes(),
            orientation: self.gizmo_state.orientation,
            ..Default::default()
        });

        let gizmo_transform =
            transform_gizmo_egui::math::Transform::from_scale_rotation_translation(
                transform.scale.as_dvec3().to_array(),
                transform.rotation.as_dquat().to_array(),
                transform.translation.as_dvec3().to_array(),
            );

        let mut interacted = false;
        ui.scope_builder(egui::UiBuilder::new().max_rect(viewport_rect), |ui| {
            ui.set_clip_rect(viewport_rect);
            if let Some((_result, new_transforms)) =
                self.gizmo_state.gizmo.interact(ui, &[gizmo_transform])
            {
                interacted = true;
                if let Some(updated) = new_transforms.first() {
                    transform.translation = Vec3::new(
                        updated.translation.x as f32,
                        updated.translation.y as f32,
                        updated.translation.z as f32,
                    );
                    transform.rotation = Quat::from_xyzw(
                        updated.rotation.v.x as f32,
                        updated.rotation.v.y as f32,
                        updated.rotation.v.z as f32,
                        updated.rotation.s as f32,
                    )
                    .normalize();
                    transform.scale = Vec3::new(
                        updated.scale.x as f32,
                        updated.scale.y as f32,
                        updated.scale.z as f32,
                    );
                }
            }
        });
        interacted
    }

    fn draw_gizmo_toolbar(&mut self, ui: &mut egui::Ui, viewport_rect: egui::Rect) -> egui::Rect {
        let overlay_position = viewport_rect.left_top() + egui::vec2(10.0, 10.0);
        let area_response = egui::Area::new(ui.id().with("viewport_gizmo_toolbar"))
            .fixed_pos(overlay_position)
            .order(egui::Order::Foreground)
            .constrain_to(viewport_rect)
            .show(ui.ctx(), |ui| {
                egui::Frame::NONE
                    .fill(egui::Color32::from_rgba_unmultiplied(22, 22, 26, 220))
                    .corner_radius(6.0)
                    .stroke(egui::Stroke::new(1.0, egui::Color32::from_gray(55)))
                    .inner_margin(egui::Margin::symmetric(6, 4))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;

                            for tool in GizmoTool::ALL {
                                let is_active = self.gizmo_state.tool == tool;
                                let button = egui::Button::new(
                                    egui::RichText::new(format!("{} · {}", tool.key(), tool.label()))
                                        .size(11.5),
                                )
                                .selected(is_active)
                                .corner_radius(4.0);

                                if ui.add(button).clicked() {
                                    self.gizmo_state.tool = tool;
                                }
                            }

                            ui.separator();
                            let (orientation_label, orientation_hint) = match self.gizmo_state.orientation {
                                GizmoOrientation::Local => ("Local", "Local object axes"),
                                GizmoOrientation::Global => ("Global", "World coordinate axes"),
                            };
                            let orientation_button = egui::Button::new(
                                egui::RichText::new(orientation_label).size(11.5),
                            )
                            .corner_radius(4.0);

                            if ui
                                .add(orientation_button)
                                .on_hover_text(orientation_hint)
                                .clicked()
                            {
                                self.gizmo_state.orientation = match self.gizmo_state.orientation {
                                    GizmoOrientation::Local => GizmoOrientation::Global,
                                    GizmoOrientation::Global => GizmoOrientation::Local,
                                };
                            }
                        });
                    });
            });
        area_response.response.rect
    }

    fn hierarchy_ui(&mut self, ui: &mut egui::Ui) {
        egui::Frame::NONE
            .inner_margin(egui::Margin::symmetric(6, 4))
            .show(ui, |ui| {
                for (entity, name) in self.entities {
                    let is_selected = *self.selected_entity == Some(*entity);
                    if ui
                        .selectable_label(is_selected, format!("{name} ({entity:?})"))
                        .clicked()
                    {
                        *self.selected_entity = Some(*entity);
                    }
                }
            });
    }

    fn inspector_ui(&mut self, ui: &mut egui::Ui) {
        let Some(entity) = *self.selected_entity else {
            ui.centered_and_justified(|ui| {
                ui.label(egui::RichText::new("No entity selected").weak());
            });
            return;
        };

        let Some((name, transform)) = &mut self.selected_components else {
            ui.label("Entity not found");
            return;
        };

        egui::Frame::NONE
            .inner_margin(egui::Margin::symmetric(8, 6))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if let Some(name) = name {
                        let mut value = name.as_str().to_owned();
                        let id_width = 65.0;
                        let edit_width = (ui.available_width() - id_width).max(60.0);
                        let response = ui.add_sized(
                            [edit_width, 22.0],
                            egui::TextEdit::singleline(&mut value).hint_text("Entity Name"),
                        );
                        if response.changed() {
                            name.set(value);
                        }
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            egui::RichText::new(format!("#{entity:?}"))
                                .size(10.5)
                                .monospace()
                                .weak(),
                        )
                        .on_hover_text(format!("Entity ID: {entity:?}"));
                    });
                });

                ui.add_space(4.0);
                ui.separator();
                ui.add_space(4.0);

                if let Some(transform) = transform {
                    egui::CollapsingHeader::new(egui::RichText::new("Transform").strong())
                        .default_open(true)
                        .show(ui, |ui| {
                            ui.add_space(2.0);
                            egui::Grid::new("transform_grid")
                                .num_columns(4)
                                .spacing([6.0, 6.0])
                                .show(ui, |ui| {
                                    ui.label("Position");
                                    draw_vec3_drag(ui, &mut transform.translation, 0.05);
                                    ui.end_row();

                                    ui.label("Rotation");
                                    let (yaw, pitch, roll) =
                                        transform.rotation.to_euler(EulerRot::YXZ);
                                    let clean_degrees = |radians: f32| {
                                        let degrees = radians.to_degrees();
                                        if degrees.abs() < 1.0e-4 { 0.0 } else { degrees }
                                    };
                                    let mut degrees = Vec3::new(
                                        clean_degrees(pitch),
                                        clean_degrees(yaw),
                                        clean_degrees(roll),
                                    );
                                    if draw_vec3_drag(ui, &mut degrees, 0.5) {
                                        transform.rotation = Quat::from_euler(
                                            EulerRot::YXZ,
                                            degrees.y.to_radians(),
                                            degrees.x.to_radians(),
                                            degrees.z.to_radians(),
                                        );
                                    }
                                    ui.end_row();

                                    ui.label("Scale");
                                    draw_vec3_drag(ui, &mut transform.scale, 0.05);
                                    ui.end_row();
                                });
                        });
                }
            });
    }
}

impl Behavior<EditorTab> for EditorTilesBehavior<'_> {
    fn tab_title_for_pane(&mut self, pane: &EditorTab) -> egui::WidgetText {
        match pane {
            EditorTab::Viewport => "Viewport".into(),
            EditorTab::Hierarchy => "Hierarchy".into(),
            EditorTab::Inspector => "Inspector".into(),
        }
    }

    fn pane_ui(&mut self, ui: &mut egui::Ui, _tile_id: TileId, pane: &mut EditorTab) -> UiResponse {
        match pane {
            EditorTab::Viewport => self.viewport_ui(ui),
            EditorTab::Hierarchy => self.hierarchy_ui(ui),
            EditorTab::Inspector => self.inspector_ui(ui),
        }
        UiResponse::None
    }

    fn is_tab_closable(&self, tiles: &Tiles<EditorTab>, tile_id: TileId) -> bool {
        !matches!(
            tiles.get(tile_id),
            Some(egui_tiles::Tile::Pane(EditorTab::Viewport))
        )
    }

    fn simplification_options(&self) -> egui_tiles::SimplificationOptions {
        egui_tiles::SimplificationOptions {
            all_panes_must_have_tabs: true,
            ..Default::default()
        }
    }

    fn tab_bar_height(&self, _style: &egui::Style) -> f32 {
        26.0
    }
}

pub(super) fn editor_ui_system(
    mut contexts: EguiContexts,
    mut tree_state: ResMut<EditorTreeState>,
    mut viewport: ResMut<ViewportState>,
    mut images: ResMut<Assets<Image>>,
    mut selected: ResMut<SelectedEntity>,
    mut pending_pick: ResMut<PendingViewportPick>,
    mut gizmo_state: ResMut<GizmoState>,
    camera_query: Query<(&EditorCamera, &GlobalTransform, &Camera)>,
    mut inspectable_query: Query<(
        Entity,
        Option<&mut Name>,
        Option<&mut Transform>,
        Has<SceneNode>,
    )>,
) -> Result {
    if viewport.texture_id.is_none() {
        let texture_id = contexts.add_image(EguiTextureHandle::Weak(viewport.image.id()));
        viewport.texture_id = Some(texture_id);
    }

    let camera_data = camera_query
        .single()
        .ok()
        .map(|(camera, global_transform, render_camera)| CameraViewData {
            view_matrix: global_transform.to_matrix().inverse(),
            projection_matrix: render_camera.clip_from_view(),
            is_controlling: camera.is_controlling,
        });

    let entities: Vec<(Entity, String)> = inspectable_query
        .iter()
        .filter(|(_, _, _, is_scene_node)| *is_scene_node)
        .map(|(entity, name, _, _)| {
            let label = name
                .map(|name| name.as_str().to_owned())
                .unwrap_or_else(|| format!("Node ({entity:?})"));
            (entity, label)
        })
        .collect();

    let selected_components = selected.0.and_then(|entity| {
        inspectable_query
            .get_mut(entity)
            .ok()
            .map(|(_, name, transform, _)| (name, transform))
    });

    let context = contexts.ctx_mut()?;
    let mut root_ui = egui::Ui::new(
        context.clone(),
        egui::Id::new("editor_root_ui"),
        egui::UiBuilder::new()
            .layer_id(egui::LayerId::background())
            .max_rect(context.content_rect()),
    );

    draw_menu_bar(&mut root_ui, &mut tree_state);

    let mut behavior = EditorTilesBehavior {
        viewport: &mut viewport,
        images: &mut images,
        selected_entity: &mut selected.0,
        pending_pick: &mut pending_pick.0,
        entities: &entities,
        selected_components,
        gizmo_state: &mut gizmo_state,
        camera_data,
    };

    egui::CentralPanel::no_frame().show(&mut root_ui, |ui| {
        tree_state.0.ui(&mut behavior, ui);
    });

    Ok(())
}

fn draw_menu_bar(ui: &mut egui::Ui, tree_state: &mut EditorTreeState) {
    egui::Panel::top("top_menu_bar").show(ui, |ui| {
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button("File", |ui| {
                if ui.button("Reset Layout").clicked() {
                    tree_state.0 = create_default_tree();
                    ui.close();
                }
            });

            ui.menu_button("Window", |ui| {
                for tab in [EditorTab::Hierarchy, EditorTab::Inspector] {
                    if ui.button(format!("{tab:?}")).clicked() {
                        let existing = tree_state.0.tiles.find_pane(&tab);
                        match existing {
                            Some(tile_id) => {
                                tree_state.0.set_visible(tile_id, true);
                                tree_state.0.make_active(|id, _| id == tile_id);
                            }
                            None => {
                                let new_id = tree_state.0.tiles.insert_pane(tab);
                                if let Some(root) = tree_state.0.root() {
                                    if let Some(egui_tiles::Tile::Container(container)) =
                                        tree_state.0.tiles.get_mut(root)
                                    {
                                        container.add_child(new_id);
                                    }
                                }
                            }
                        }
                        ui.close();
                    }
                }
            });
        });
    });
}

fn draw_vec3_drag(ui: &mut egui::Ui, vector: &mut Vec3, speed: f32) -> bool {
    let mut changed = false;
    for (label, value, color) in [
        ("X", &mut vector.x, egui::Color32::from_rgb(220, 80, 80)),
        ("Y", &mut vector.y, egui::Color32::from_rgb(90, 200, 90)),
        ("Z", &mut vector.z, egui::Color32::from_rgb(80, 140, 240)),
    ] {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            ui.colored_label(color, label);
            if ui
                .add(egui::DragValue::new(value).speed(speed).fixed_decimals(2))
                .changed()
            {
                changed = true;
            }
        });
    }
    changed
}
