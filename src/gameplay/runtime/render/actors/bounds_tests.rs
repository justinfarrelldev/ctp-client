//! Fileless source-sized overhang, selection and fortification exclusion proofs.
use super::{bounds,hits,stacks::Presented};
use crate::gameplay::{model::GameState,runtime::{Camera,MovementInputState,animation::{ActorPose,Facing},textures::{GameplayTextures,units::probe::Visual}}};
use sdl2::rect::Rect;

/// Pure known source metadata, including a much wider shadow than its map cell.
fn visual(flipped:bool)->Visual {
    Visual {key:(3_u16,0_usize,2_u8,0_u16),size:(240_u32,180_u32),hotpoint:(200_i32,160_i32),shield:(70_i32,10_i32),flipped,alpha:255_u8,delta:(-30_i32,-20_i32)}
}
/// One permitted own observed representative, never an inferred foreign stack.
fn actor(state:&GameState,position:(i32,i32),facing:Facing)->Presented<'_> {
    Presented {unit:&state.units[0_usize],sprite:Some(3_u16),duration:1000_u64,pose:ActorPose {position,facing,moving:true,elapsed:100_u64,idle_delay:0_u16},visual:Some(visual(facing.flipped())),fortified:false,count:1_usize,health:None}
}

#[test]
fn complete_actor_bounds_keep_reflected_shadow_overhang_beyond_the_canonical_cell() {
    let _scope=crate::gameplay::display::Scope::new((800_u32,600_u32));let mut state=GameState::new(32_u16,32_u16,1_u8,42_u64);state.selected_unit=None;
    let input=MovementInputState::default();let textures=GameplayTextures::without_assets_for_test();let screen=Rect::new(0_i32,0_i32,800_u32,600_u32);
    for delta in [(1_i32,-1_i32),(-1_i32,1_i32)] {
        let facing=Facing::from_delta(delta);let camera=Camera::centered_on_selected(&state);
        let presented=actor(&state,(800_i32,600_i32),facing);
        let source=presented.visual.expect("explicit source metadata");
        let body=hits::sprite_bounds(source.size.0,source.size.1,source.hotpoint,source.delta,presented.pose,&camera);
        let complete=bounds::actor(&textures,&state,&camera,&input,&presented);
        assert!(complete.contains_rect(body),"current reflected source bitmap/hotpoint/delta is never shrunk to its canonical tile");
        if body.has_intersection(screen) {assert!(complete.has_intersection(screen),"shadow overhang alone keeps the actor");}
    }
}

#[test]
fn selection_and_fortification_can_keep_an_actor_with_a_completely_offscreen_body() {
    let _scope=crate::gameplay::display::Scope::new((800_u32,600_u32));let mut state=GameState::new(32_u16,32_u16,1_u8,42_u64);state.selected_unit=None;
    let textures=GameplayTextures::without_assets_for_test();let input=MovementInputState::default();let camera=Camera::centered_on_selected(&state);
    let unchanged=state.units[0_usize].position;
    let mut presented=actor(&state,(0_i32,0_i32),Facing::from_delta((1_i32,-1_i32)));
    let mut source=visual(false);source.hotpoint=(3000_i32,3000_i32);source.shield=(-3000_i32,-3000_i32);presented.visual=Some(source);
    let screen=Rect::new(0_i32,0_i32,800_u32,600_u32);
    assert!(!bounds::actor(&textures,&state,&camera,&input,&presented).has_intersection(screen),"truly offscreen components can be rejected");
    presented.fortified=true;
    assert!(bounds::actor(&textures,&state,&camera,&input,&presented).has_intersection(screen),"actual tile-sized fortification remains visible");
    presented.fortified=false;state.selected_unit=Some(presented.unit.id);
    let selected=actor(&state,(0_i32,0_i32),Facing::from_delta((1_i32,-1_i32)));
    let selected=Presented {visual:Some(source),..selected};
    assert!(bounds::actor(&textures,&state,&camera,&input,&selected).has_intersection(screen),"source/fallback selection brackets remain visible even without body ink");
    assert_eq!(state.units[0_usize].position,unchanged,"bounds never execute canonical movement");
}
