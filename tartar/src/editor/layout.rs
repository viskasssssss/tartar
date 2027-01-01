use bevy::prelude::*;
use egui_tiles::{Linear, LinearDir, Tiles, Tree};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum EditorTab {
    Viewport,
    Hierarchy,
    Inspector,
}

#[derive(Resource)]
pub(super) struct EditorTreeState(pub Tree<EditorTab>);

pub(super) fn setup_tiles_layout(mut commands: Commands) {
    commands.insert_resource(EditorTreeState(create_default_tree()));
}

pub(super) fn create_default_tree() -> Tree<EditorTab> {
    let mut tiles = Tiles::default();

    let hierarchy_pane = tiles.insert_pane(EditorTab::Hierarchy);
    let hierarchy = tiles.insert_tab_tile(vec![hierarchy_pane]);

    let viewport_pane = tiles.insert_pane(EditorTab::Viewport);
    let viewport = tiles.insert_tab_tile(vec![viewport_pane]);

    let inspector_pane = tiles.insert_pane(EditorTab::Inspector);
    let inspector = tiles.insert_tab_tile(vec![inspector_pane]);

    let mut root_layout = Linear::new(LinearDir::Horizontal, vec![hierarchy, viewport, inspector]);
    root_layout.shares.set_share(hierarchy, 0.20);
    root_layout.shares.set_share(viewport, 0.55);
    root_layout.shares.set_share(inspector, 0.25);

    let root = tiles.insert_container(root_layout);
    Tree::new("editor_tiles_tree", root, tiles)
}
