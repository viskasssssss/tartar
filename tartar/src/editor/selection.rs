use bevy::prelude::*;

/// The currently selected scene entity. `None` means the selection is cleared.
#[derive(Resource, Default)]
pub(super) struct SelectedEntity(pub Option<Entity>);

/// Entity currently under the viewport cursor.
#[derive(Resource, Default)]
pub(super) struct HoveredEntity(pub Option<Entity>);

/// A click queued by the viewport UI. The position is normalized to the
/// viewport rectangle (0..1, top-left origin).
#[derive(Resource, Default)]
pub(super) struct PendingViewportPick(pub Option<Vec2>);
