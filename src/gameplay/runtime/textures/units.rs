//! Lazy directional SPR uploads; all action tables stay in memory, art is read-only.

extern crate alloc;

use alloc::collections::{BTreeMap, btree_map::Entry};
use std::path::Path;

use sdl2::render::TextureCreator;
use sdl2::video::WindowContext;

use super::{UnitTexture,texture_from_frame};
use crate::gameplay::assets::load_unit_sprite;
use crate::gameplay::assets::sprite::{SpriteActionAsset, SpriteGroupAsset};
use crate::gameplay::runtime::animation::{ActorPose, move_duration};
use crate::gameplay::GameplayError;
/// Metadata-only sample identity and deadlines shared with ordinary drawing.
pub(in crate::gameplay::runtime) mod probe;

#[cfg(test)]
mod battle_tests;
/// Metadata-only demand probes must agree with native drawing and never upload.
#[cfg(test)]
mod demand_tests;

/// A sampled source frame and its sequence-specific drawing metadata.
pub(in crate::gameplay::runtime) struct UnitDraw<'frame, 'texture> {
    /// Cached image/hotspot/herald anchor, with sampled alpha already applied.
    pub(in crate::gameplay::runtime) frame: &'frame UnitTexture<'texture>,
    /// Immutable sprite/action/stored-facing/image identity, never elapsed time.
    pub(in crate::gameplay::runtime) key:(u16,usize,u8,u16),
    /// Same original packed RGBA already uploaded by the standalone fallback.
    pub(in crate::gameplay::runtime) rgba:&'frame [u8],
    /// Current source animation opacity, retained separately from image pixels.
    pub(in crate::gameplay::runtime) alpha:u8,
    /// Reflect western facings using SDL, not another copy of the pixels.
    pub(in crate::gameplay::runtime) flipped: bool,
    /// Original per-frame delta, reflected for western directions.
    pub(in crate::gameplay::runtime) delta: (i32, i32),
}

/// Explicit source action with an optional original fake-death opacity override.
#[derive(Clone,Copy)]
struct BattleSample {
    /// Original nonnegative source action slot.
    action:usize,
    /// Fake-death15-i opacity, also freezing image zero and zero motion.
    opacity:Option<u8>,
}

/// Shared by sprite ID so barbarians do not duplicate warrior artwork.
#[derive(Default)]
pub(super) struct UnitTextures<'texture> {
    /// Decoded actions and animation tables for supported unit art.
    assets: BTreeMap<u16, SpriteGroupAsset>,
    /// Failed immutable source lookups; optional art must not be decoded each frame.
    failures:BTreeMap<u16,GameplayError>,
    /// Lazy uploads keyed by sprite, action, stored facing and image frame.
    frames: BTreeMap<(u16, usize, u8, u16), UnitTexture<'texture>>,
}

impl<'texture> UnitTextures<'texture> {
    /// Loads supported retail actors once; an asset failure is fatal in live mode.
    pub(super) fn load(root: &Path, strict: bool) -> Result<Self, GameplayError> {
        let mut result = Self::default();
        for id in [2_u16, 3_u16] {
            match result.ensure(root,id) {
                Err(error) if strict => return Err(error),
                Ok(()) | Err(_) => {}
            }
        }
        Ok(result)
    }

    /// Lazily loads an installed retail actor exactly once, irrespective of owner.
    pub(super) fn ensure(&mut self, root: &Path, id: u16) -> Result<(), GameplayError> {
        self.ensure_using(id,||load_unit_sprite(root,id))
    }

    /// One source attempt per sprite/session, including failures; never mutates world facts.
    fn ensure_using(&mut self,id:u16,load:impl FnOnce()->Result<SpriteGroupAsset,GameplayError>)->Result<(),GameplayError> {
        if self.assets.contains_key(&id) {return Ok(());}
        if let Some(error)=self.failures.get(&id) {return Err(error.clone());}
        match load() {
            Ok(asset)=>{self.assets.insert(id,asset);Ok(())},
            Err(error)=>{self.failures.insert(id,error.clone());Err(error)},
        }
    }

    /// One leg and one animation cycle use the identical speed-scaled duration.
    pub(super) fn duration(&self, sprite_id: u16, speed: i32, enabled: bool) -> u64 {
        let playback = self
            .assets
            .get(&sprite_id)
            .and_then(|group| group.actions.iter().find(|action| action.action_index == 0))
            .map_or(0, |action| action.animation.playback_time);
        move_duration(playback, speed, enabled)
    }

    /// Selects the original action/frame table and reflects its image and anchor.
    pub(super) fn sample(
        &mut self,
        creator: &'texture TextureCreator<WindowContext>,
        sprite_id: u16,
        pose: ActorPose,
        duration: u64,
        enabled: bool,
    ) -> Result<Option<UnitDraw<'_, 'texture>>, GameplayError> {
        self.sample_inner(creator,sprite_id,pose,duration,enabled,None)
    }

    /* battleviewactor.cpp::DrawDirect uses full directional source actions at1x;
     * ProcessAttack requests UNITACTION_ATTACK, with no invented move animation
     * standing in for a missing attack. Idle alone may fall back to move.
     */
    /// Samples an explicitly requested Battle View action using its own metadata.
    pub(super) fn battle_sample(&mut self,creator:&'texture TextureCreator<WindowContext>,sprite_id:u16,mut pose:ActorPose,action:usize)->Result<Option<UnitDraw<'_, 'texture>>,GameplayError> {
        let source=self.assets.get(&sprite_id).and_then(|group|group.actions.iter().find(|candidate|candidate.action_index==action));
        let requested=source.map_or(2_usize,|candidate| {let duration=u64::from(candidate.animation.playback_time).max(1_u64);if action==1_usize&&pose.elapsed>=duration {pose.elapsed=pose.elapsed.saturating_sub(duration);2_usize}else{action}});
        self.sample_inner(creator,sprite_id,pose,0_u64,true,Some(BattleSample {action:requested,opacity:None}))
    }

    /* ctp2_source/ctp2_code/ui/interface/battleevent.cpp::ProcessDeath requires
     * HasDeath AND UNITACTION_VICTORY; ctp2_source/ctp2_code/gfx/spritesys/battleviewactor.cpp::MakeFakeDeath
     * uses image zero/zero deltas and15-i transparency for15 frames/1500ms.
     * Retirement here affects only an explicitly dying presentation, never a
     * canonical unit, hidden casualty inference or a living actor sharing art.
     */
    /// Samples a received/mock explicit death, retiring only its rendered actor.
    pub(super) fn battle_death_sample(&mut self,creator:&'texture TextureCreator<WindowContext>,sprite_id:u16,mut pose:ActorPose)->Result<Option<UnitDraw<'_, 'texture>>,GameplayError> {
        let Some(group)=self.assets.get(&sprite_id) else{return Ok(None);};let (action,duration)=death_spec(group);if pose.elapsed>=duration {return Ok(None);}
        let request=action.map_or_else(||{let step=pose.elapsed.saturating_mul(15_u64).div_euclid(1500_u64);pose.elapsed=0_u64;BattleSample {action:2_usize,opacity:Some(u8::try_from(15_u64.saturating_sub(step).saturating_mul(17_u64)).unwrap_or(0_u8))}},|action|BattleSample {action,opacity:None});
        self.sample_inner(creator,sprite_id,pose,0_u64,true,Some(request))
    }

    /// Bounds metadata needs no native upload or animation-deadline enumeration.
    pub(super) fn visual(&self,sprite_id:u16,pose:ActorPose,duration:u64,enabled:bool)->Result<Option<probe::Visual>,GameplayError> {
        let Some(group)=self.assets.get(&sprite_id) else{return Ok(None);};
        probe::sample(group,sprite_id,pose,duration,enabled,None).map(|sample|sample.map(|sample|sample.visual))
    }

    /// Metadata inspection never uploads or mutates a cached source texture.
    pub(super) fn probe(&self, sprite_id:u16, pose:ActorPose, duration:u64, enabled:bool)->Result<Option<probe::Probe>,GameplayError> {
        let Some(group)=self.assets.get(&sprite_id) else{return Ok(None);};
        probe::sample(group,sprite_id,pose,duration,enabled,None).map(|sample|sample.map(|sample|sample.probe()))
    }

    /// Inspect explicit battle image/death boundaries without native uploads.
    pub(super) fn battle_probe(&self,sprite_id:u16,mut pose:ActorPose,action:crate::gameplay::ui_model::battle::Action)->Result<Option<probe::Probe>,GameplayError> {
        use crate::gameplay::ui_model::battle::Action;
        let Some(group)=self.assets.get(&sprite_id) else{return Ok(None);};
        let mut boundary=None;
        let request=match action {
            Action::Death=>{
                let (source,duration)=death_spec(group);
                if pose.elapsed>=duration {return Ok(None);}
                boundary=Some(duration.saturating_sub(pose.elapsed));
                source.map_or_else(|| {
                    let step=pose.elapsed.saturating_mul(15_u64).div_euclid(1500_u64);
                    boundary=Some(100_u64.saturating_sub(pose.elapsed.rem_euclid(100_u64)).min(duration.saturating_sub(pose.elapsed)));
                    pose.elapsed=0_u64;
                    BattleSample {action:2_usize,opacity:Some(u8::try_from(15_u64.saturating_sub(step).saturating_mul(17_u64)).unwrap_or(0_u8))}
                },|death_action|BattleSample {action:death_action,opacity:None})
            }
            Action::Idle=>BattleSample {action:2_usize,opacity:None},
            Action::Attack=>{
                let source=group.actions.iter().find(|candidate|candidate.action_index==1_usize);
                let requested=source.map_or(2_usize,|source| {
                    let duration=u64::from(source.animation.playback_time).max(1_u64);
                    if pose.elapsed>=duration {pose.elapsed=pose.elapsed.saturating_sub(duration);2_usize}
                    else {boundary=Some(duration.saturating_sub(pose.elapsed));1_usize}
                });
                BattleSample {action:requested,opacity:None}
            }
        };
        let Some(sample)=probe::sample(group,sprite_id,pose,0_u64,true,Some(request))? else{return Ok(None);};
        let mut probe=sample.probe();
        probe.next=probe.next.into_iter().chain(boundary).min();
        Ok(Some(probe))
    }

    /// Shared upload/cache path; world sampling semantics remain unchanged.
    fn sample_inner(&mut self,creator:&'texture TextureCreator<WindowContext>,sprite_id:u16,pose:ActorPose,duration:u64,enabled:bool,requested:Option<BattleSample>)->Result<Option<UnitDraw<'_, 'texture>>,GameplayError> {
        let Some(group) = self.assets.get(&sprite_id) else {
            return Ok(None);
        };
        let Some(sample)=probe::sample(group,sprite_id,pose,duration,enabled,requested)? else{return Ok(None);};
        let frame=sample.frame;
        let visual=sample.visual;
        let key=visual.key;
        if let Entry::Vacant(entry) = self.frames.entry(key) {
            entry.insert(UnitTexture {
                sprite: texture_from_frame(creator, frame)?,
                mask: alloc::sync::Arc::new(
                    crate::gameplay::runtime::actor_hits::HitMask::from_rgba(
                        u32::from(frame.width),
                        u32::from(frame.height),
                        &frame.rgba,
                    )?,
                ),
                shield:visual.shield,
            });
        }
        let Some(texture) = self.frames.get_mut(&key) else {
            return Ok(None);
        };
        texture.sprite.texture.set_alpha_mod(visual.alpha);
        Ok(Some(UnitDraw {
            frame: texture,
            key,
            rgba:&frame.rgba,
            alpha:visual.alpha,
            flipped:visual.flipped,
            delta:visual.delta,
        }))
    }
}

/// Original `ProcessDeath` action choice; the misleading VICTORY slot needs its flag.
fn death_spec(group:&SpriteGroupAsset)->(Option<usize>,u64) {
    group.actions.iter().find(|action|group.has_death&&action.action_index==3_usize&&!action.animation.frames.is_empty()).map_or((None,1500_u64),|action|(Some(3_usize),u64::from(action.animation.playback_time).max(1_u64)))
}

/// CTP2 idles fall back to the MOVE action when the group has no IDLE sprite.
fn action_for_pose(group: &SpriteGroupAsset, moving: bool) -> Option<&SpriteActionAsset> {
    let requested = if moving { 0_usize } else { 2_usize };
    group
        .actions
        .iter()
        .find(|action| action.action_index == requested)
        .or_else(|| group.actions.iter().find(|action| action.action_index == 0))
}
