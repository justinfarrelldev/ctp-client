//! Exact offered transport preview, never ordinary ship-over-land pathfinding.
use super::{MovementInputState,MovementPathPreview};
use crate::gameplay::{model::{GameState,MapPoint},ui_model::{InGameUiModel,transport}};

/// Native hover and drag share the complete selected/all landing admission.
pub(super) fn preview(input:&mut MovementInputState,state:&GameState,ui:&InGameUiModel,target:MapPoint) {
    if input.active_unit()!=state.selected_unit||input.active_unit().is_none()||input.attack_targeting()||input.presentation_stale(state) {return;}
    if transport::landing_plan(state,ui,target).is_some() {
        if let Some(unit)=state.selected_unit() {
            input.preview=Some(MovementPathPreview {unit_id:unit.id,origin:unit.position,good_path:vec![target],bad_path:Vec::new(),offer:Some("Unload")});
        }
    }
}
