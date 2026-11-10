//! Fileless injected original death policy and native texture-alpha isolation.
use super::{UnitTextures,death_spec};
use crate::gameplay::{assets::sprite::{SpriteActionAsset,SpriteAnimation,SpriteGroupAsset,SpriteFileType,SpriteImageKind,SpriteFrame},runtime::{animation::{ActorPose,Facing},test_support::with_canvas}};

/// Tiny injected raw image/action; no assets or filesystem are touched.
fn action(index:usize)->SpriteActionAsset {
    SpriteActionAsset {action_index:index,image_kind:SpriteImageKind::Faced,frames:vec![SpriteFrame {width:2_u16,height:2_u16,hotpoint:(0_i32,0_i32),facing:0_u8,frame_index:0_u16,rgba:vec![255_u8;16_usize]}],animation:SpriteAnimation {animation_type:0_u16,frames:vec![0_u16],deltas:vec![(0_i32,0_i32)],transparencies:vec![15_u16],playback_time:400_u16,delay:0_u16}}
}
/// Supplied source-style metadata, not a combat result or data repair.
fn group()->SpriteGroupAsset {SpriteGroupAsset {version:0_u32,file_type:SpriteFileType::Unit,actions:vec![action(2_usize)],has_death:false,has_directional:false,shield_points:vec![]}}
#[test]
fn gameplay_sprites_load_once_for_living_frames_and_missing_optional_art() {
    let mut textures=UnitTextures::default();
    let calls=core::cell::Cell::new(0_u8);
    for _frame in 0_u8..5_u8 {
        textures.ensure_using(3_u16,|| {calls.set(calls.get()+1_u8);Ok(group())}).expect("inert sprite");
        let missing=textures.ensure_using(999_u16,|| {calls.set(calls.get()+1_u8);Err(crate::gameplay::asset_error("missing sprite".to_owned()))});
        assert_eq!(missing,Err(crate::gameplay::asset_error("missing sprite".to_owned())),"strict error/optional fallback unchanged");
    }
    assert_eq!(calls.get(),2_u8,"one installed decode and one failed decode, not per-frame archive reads");
}

#[test]
fn battle_view_death_policy_requires_both_source_flag_and_actual_animation() {
    let mut asset=group();assert_eq!(death_spec(&asset),(None,1500_u64),"original fake-death fallback");asset.actions.push(action(3_usize));assert_eq!(death_spec(&asset),(None,1500_u64),"VICTORY slot alone is not permission to treat a victory as death");asset.has_death=true;assert_eq!(death_spec(&asset),(Some(3_usize),400_u64),"original ProcessDeath uses VICTORY only with HasDeath");asset.actions[1_usize].animation.frames.clear();assert_eq!(death_spec(&asset),(None,1500_u64),"missing death animation must fade safely");
}
#[test]
fn battle_view_death_fade_uses_fifteen_steps_and_cannot_leak_alpha_into_alive_sprite() {
    let result=with_canvas((32_u32,32_u32),|canvas| {let creator=canvas.texture_creator();let mut textures=UnitTextures::default();let mut asset=group();asset.actions[0_usize].animation.frames=vec![1_u16,0_u16];let mut second=asset.actions[0_usize].frames[0_usize].clone();second.frame_index=1_u16;second.hotpoint=(8_i32,9_i32);asset.actions[0_usize].frames.push(second);textures.assets.insert(3_u16,asset);let pose=ActorPose {position:(0_i32,0_i32),facing:Facing::from_delta((1_i32,-1_i32)),moving:false,elapsed:0_u64,idle_delay:0_u16};
        for (elapsed,alpha) in [(0_u64,255_u8),(100_u64,238_u8),(1400_u64,17_u8)] {let sample=textures.battle_death_sample(&creator,3_u16,ActorPose {elapsed,..pose}).map_err(|error|error.to_string())?.ok_or("visible death frame")?;assert_eq!(sample.frame.sprite.texture.alpha_mod(),alpha,"source15-i transparency, not render-count fading");assert_eq!(sample.delta,(0_i32,0_i32),"fake death has zero motion");assert_eq!(sample.frame.sprite.hotpoint,(0_i32,0_i32),"raw image zero, not first image in the idle animation table");}
        assert!(textures.battle_death_sample(&creator,3_u16,ActorPose {elapsed:1500_u64,..pose}).map_err(|error|error.to_string())?.is_none(),"retire only the explicitly dying presentation after source duration");let alive=textures.battle_sample(&creator,3_u16,pose,2_usize).map_err(|error|error.to_string())?.ok_or("alive shared sprite")?;assert_eq!(alive.frame.sprite.texture.alpha_mod(),255_u8,"shared SPR cache never fades a living actor");assert_eq!(alive.frame.sprite.hotpoint,(8_i32,9_i32),"alive idle animation still uses its own frame table");let shared=textures.battle_sample(&creator,3_u16,ActorPose {elapsed:200_u64,..pose},2_usize).map_err(|error|error.to_string())?.ok_or("same cached raw frame")?;assert_eq!(shared.frame.sprite.texture.alpha_mod(),255_u8,"the exact faded cached texture must reset for a living actor");assert_eq!(shared.frame.sprite.hotpoint,(0_i32,0_i32),"same raw image zero reused safely");if let Some(death_asset)=textures.assets.get_mut(&3_u16) {death_asset.has_death=true;death_asset.actions.push(action(3_usize));}assert!(textures.battle_death_sample(&creator,3_u16,ActorPose {elapsed:399_u64,..pose}).map_err(|error|error.to_string())?.is_some(),"real source death clip visible until metadata end");assert!(textures.battle_death_sample(&creator,3_u16,ActorPose {elapsed:400_u64,..pose}).map_err(|error|error.to_string())?.is_none(),"real source death uses its duration, not fallback1500ms");Ok(())});assert!(result.is_ok(),"native death alpha policy: {result:?}");
}
