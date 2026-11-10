//! Metadata-only clock probes versus the actual injected native sprite sampler.
use super::UnitTextures;
use crate::gameplay::{
    assets::sprite::{SpriteActionAsset, SpriteAnimation, SpriteFileType, SpriteFrame, SpriteGroupAsset, SpriteImageKind},
    runtime::{animation::{ActorPose, Facing}, test_support::with_canvas},
};

/// Entire source and pixels live in memory, with two distinct image/alpha/delta slots.
fn source() -> SpriteGroupAsset {
    let frames = (0_u16..2_u16).map(|index| SpriteFrame {
        width:2_u16, height:2_u16, hotpoint:(1_i32, 2_i32), facing:0_u8,
        frame_index:index, rgba:vec![if index==0_u16 {255_u8} else {89_u8};16_usize],
    }).collect();
    SpriteGroupAsset {version:0_u32, file_type:SpriteFileType::Unit, has_death:false,
        has_directional:false, shield_points:Vec::new(), actions:vec![SpriteActionAsset {
            action_index:2_usize, image_kind:SpriteImageKind::Faced, frames,
            animation:SpriteAnimation {animation_type:1_u16, frames:vec![0_u16,1_u16],
                deltas:vec![(0_i32,0_i32),(2_i32,-1_i32)], transparencies:vec![15_u16,12_u16],
                playback_time:1000_u16, delay:200_u16},
        }]}
}

/// A new phase may be inspected without triggering its ordinary first-use upload.
#[test]
fn demand_probe_never_uploads_and_matches_native_sample_identity_alpha_and_delta() {
    let result = with_canvas((32_u32,32_u32), |canvas| {
        let creator = canvas.texture_creator();
        let mut textures = UnitTextures::default();
        textures.assets.insert(3_u16, source());
        for reflected in [false,true] {
            for elapsed in [0_u64,499_u64,500_u64,999_u64,1000_u64,1199_u64,1200_u64] {
                let pose = ActorPose {position:(0_i32,0_i32), facing:Facing::from_delta(if reflected {(-1_i32,-1_i32)} else {(1_i32,1_i32)}), moving:false, elapsed,idle_delay:0_u16};
                let before = textures.frames.len();
                let probe = textures.probe(3_u16,pose,1000_u64,true).map_err(|error|error.to_string())?.ok_or("source probe")?;
                assert_eq!(textures.frames.len(),before,"probing a future phase must not allocate native pixels");
                let drawn = textures.sample(&creator,3_u16,pose,1000_u64,true).map_err(|error|error.to_string())?.ok_or("source native sample")?;
                assert_eq!(probe.visual.key,drawn.key,"raw image/action/facing identity matches native sampling");
                assert_eq!(probe.visual.alpha,drawn.alpha,"exact original opacity matches native sampling");
                assert_eq!(probe.visual.delta,drawn.delta,"directional displacement matches native sampling");
                assert_eq!(probe.visual.flipped,drawn.flipped,"source reflection matches native sampling");
                assert_eq!(probe.visual.size,(2_u32,2_u32),"probe preserves actual source dimensions");
                assert_eq!(probe.next.is_some_and(|next|next>0_u64),!reflected,"only default-facing source idle schedules a clip; retained other facing is held without a timer");
            }
        }
        Ok(())
    });
    assert!(result.is_ok(),"metadata demand versus source native sprites: {result:?}");
}

/// Explicit attack completion and death fade/retirement never become stale frames.
#[test]
fn battle_metadata_probe_schedules_attack_idle_and_explicit_death_boundaries() {
    use crate::gameplay::ui_model::battle::Action;
    let mut textures=UnitTextures::default();let mut asset=source();
    let mut attack=asset.actions[0_usize].clone();attack.action_index=1_usize;attack.animation.animation_type=0_u16;attack.animation.playback_time=400_u16;asset.actions.push(attack);
    textures.assets.insert(3_u16,asset);
    let pose=|elapsed|ActorPose {position:(0_i32,0_i32),facing:Facing::from_delta((1_i32,-1_i32)),moving:false,elapsed,idle_delay:0_u16};
    for (elapsed,action,image,next) in [(0_u64,1_usize,0_u16,200_u64),(199_u64,1_usize,0_u16,1_u64),(200_u64,1_usize,1_u16,200_u64),(399_u64,1_usize,1_u16,1_u64),(400_u64,2_usize,0_u16,500_u64)] {
        let sample=textures.battle_probe(3_u16,pose(elapsed),Action::Attack).expect("explicit attack probe").expect("visible actor");
        assert_eq!((sample.visual.key.1,sample.visual.key.3,sample.next),(action,image,Some(next)),"source attack/idle boundary at{elapsed}");
    }
    for (elapsed,alpha,next) in [(0_u64,255_u8,100_u64),(99_u64,255_u8,1_u64),(100_u64,238_u8,100_u64),(1499_u64,17_u8,1_u64)] {
        let sample=textures.battle_probe(3_u16,pose(elapsed),Action::Death).expect("explicit death probe").expect("visible fade");
        assert_eq!((sample.visual.alpha,sample.visual.key.3,sample.next),(alpha,0_u16,Some(next)),"original fake-death raw-zero opacity/retirement at{elapsed}");
    }
    assert!(textures.battle_probe(3_u16,pose(1500_u64),Action::Death).expect("completed death").is_none(),"explicit death retirement has no body/herald or further timer");
    let death_source=textures.assets.get_mut(&3_u16).expect("inert source");death_source.has_death=true;
    let mut death=death_source.actions[1_usize].clone();death.action_index=3_usize;death_source.actions.push(death);
    assert_eq!(textures.battle_probe(3_u16,pose(399_u64),Action::Death).expect("real death probe").expect("visible source clip").next,Some(1_u64),"actual source death clip completion is a visual boundary");
    assert!(textures.battle_probe(3_u16,pose(400_u64),Action::Death).expect("retired source clip").is_none(),"real death uses source duration");
    assert!(textures.frames.is_empty(),"all battle/death probes remain native-upload-free");
}

/// Source AddIdle(NoIdleJustDelay) must not run look-around in a retained travel facing.
#[test]
fn source_world_idle_holds_first_frame_and_has_no_timer_outside_default_facing() {
    let mut textures=UnitTextures::default();textures.assets.insert(3_u16,source());let pose=ActorPose {position:(0_i32,0_i32),facing:Facing::from_delta((1_i32,-1_i32)),moving:false,elapsed:500_u64,idle_delay:0_u16};let idle=textures.probe(3_u16,pose,1000_u64,true).expect("source").expect("actor");assert_eq!(idle.visual.key.3,0_u16,"UnitActor::Process AddIdle(m_facing !=3) suppresses non-default look-around");assert_eq!(idle.next,None,"stationary held facing is not an endlessly running animation timer");
}
/// Actual per-actor delay addition is presentation-only, not synchronized endless idle loops.
#[test]
fn source_world_idle_uses_original_delay_plus_injected_actor_jitter() {
    let mut textures=UnitTextures::default();textures.assets.insert(3_u16,source());let state=crate::gameplay::model::GameState::new(12_u16,12_u16,1_u8,1_u64);let mut unit=state.units[0_usize].clone();unit.id=crate::gameplay::model::UnitId(1_u32);let mut actors=crate::gameplay::runtime::animation::ActorAnimations::default();actors.now_ms=1900_u64;let pose=actors.pose(&unit,&crate::gameplay::runtime::Camera::for_test_identity(),1000_u64);let idle=textures.probe(3_u16,pose,1000_u64,true).expect("source").expect("actor");assert_eq!(idle.visual.key.3,0_u16,"source1000ms clip then200+748ms idle wait; no second continuous look-around at1900");assert_eq!(idle.next,Some(548_u64),"next changed image at1948+500, not repeated polling through rest");
}

/// Widening repairs source uint16 idle-delay overflow; fallback/sequential clips do not walk in place.
#[test]
fn source_idle_delay_never_wraps_and_missing_or_finished_idle_has_no_animation_timer() {
    let mut textures=UnitTextures::default();let mut asset=source();asset.actions[0_usize].animation.delay=u16::MAX;textures.assets.insert(3_u16,asset);let pose=ActorPose {position:(0_i32,0_i32),facing:Facing::from_delta((1_i32,1_i32)),moving:false,elapsed:66000_u64,idle_delay:1999_u16};let idle=textures.probe(3_u16,pose,1000_u64,true).expect("source").expect("actor");assert_eq!(idle.visual.key.3,0_u16,"long source rest, not wrapped delay");assert_eq!(idle.next,Some(3034_u64),"65535+1999 delay stays67534ms with source image boundary500ms into next clip");
    let group=textures.assets.get_mut(&3_u16).expect("inert source");group.actions[0_usize].animation.animation_type=0_u16;let sequential=textures.probe(3_u16,ActorPose {elapsed:1000_u64,..pose},1000_u64,true).expect("source").expect("actor");assert_eq!((sequential.visual.key.3,sequential.next),(0_u16,None),"completed sequential idle rests on image0, no frozen last look-around pose or endless wake");textures.assets.get_mut(&3_u16).expect("inert source").actions[0_usize].action_index=0_usize;let fallback=textures.probe(3_u16,ActorPose {elapsed:500_u64,..pose},1000_u64,true).expect("move art fallback").expect("actor");assert_eq!((fallback.visual.key.1,fallback.visual.key.3,fallback.next),(0_usize,0_u16,None),"no idle artwork means first move image held, never idle walk-in-place");
}

/// Frozen graphics and missing art do not create timers or fabricated substitutions.
#[test]
fn disabled_and_missing_sprite_probes_have_no_visual_deadline_or_gpu_side_effects() {
    let mut textures = UnitTextures::default();
    textures.assets.insert(3_u16,source());
    let pose = ActorPose {position:(0_i32,0_i32),facing:Facing::from_delta((1_i32,1_i32)),moving:false,elapsed:999_u64,idle_delay:0_u16};
    let disabled = textures.probe(3_u16,pose,1000_u64,false).expect("source metadata").expect("known frame");
    assert_eq!(disabled.visual.key.3,0_u16,"disabled animation retains source image zero");
    assert_eq!(disabled.next,None,"disabled clock cannot sustain a redraw timer");
    assert!(textures.probe(999_u16,pose,1000_u64,true).expect("unknown source is explicit").is_none(),"unknown sprites do not become another unit");
    assert!(textures.frames.is_empty(),"metadata-only queries leave every native frame unallocated");
}
