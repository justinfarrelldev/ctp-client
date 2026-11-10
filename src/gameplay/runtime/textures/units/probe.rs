//! Pure source sampling shared by drawing and redraw-deadline inspection.
use super::{BattleSample, action_for_pose};
use crate::gameplay::{
    GameplayError, asset_error,
    assets::sprite::{SpriteActionAsset, SpriteFrame, SpriteGroupAsset},
    runtime::animation::{ActorPose, frame_sample, frame_sample_with_delay, move_duration, next_frame_change,next_frame_change_with_delay},
};

/// Exact source visual identity, independent of mutable GPU texture state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::gameplay::runtime) struct Visual {
    /// Sprite/action/facing/raw-image identity, never elapsed time or a pointer.
    pub(in crate::gameplay::runtime) key: (u16, usize, u8, u16),
    /// Source image dimensions before native camera zoom.
    pub(in crate::gameplay::runtime) size: (u32, u32),
    /// Original sprite hotpoint, reflected by the ordinary bounds helper.
    pub(in crate::gameplay::runtime) hotpoint: (i32, i32),
    /// Existing source action shield anchor; shared with herald/HP/flag bounds.
    pub(in crate::gameplay::runtime) shield:(i32,i32),
    /// Original directional reflection, separate from source stored facing.
    pub(in crate::gameplay::runtime) flipped: bool,
    /// Exact source alpha, not a fabricated alive/dead flag.
    pub(in crate::gameplay::runtime) alpha: u8,
    /// Already-reflected source image displacement.
    pub(in crate::gameplay::runtime) delta: (i32, i32),
}

/// Owned probe contains no SDL/native/font/model references or texture mutation.
pub(in crate::gameplay::runtime) struct Probe {
    /// The exact visual signature sampled by ordinary drawing.
    pub(in crate::gameplay::runtime) visual: Visual,
    /// Positive delay until the next different image/delta/alpha sample.
    pub(in crate::gameplay::runtime) next: Option<u64>,
}

/// Borrowed source artifacts needed only for one ordinary image upload/sample.
pub(super) struct Sample<'asset> {
    /// Raw immutable decoded image, never another source decode.
    pub(super) frame: &'asset SpriteFrame,
    /// Exact action supplies the source herald anchor.
    pub(super) action: &'asset SpriteActionAsset,
    /// Owned identity shared by drawing and demand inspection.
    pub(super) visual: Visual,
    /// Exact effective source clock, including disabled-animation freezing.
    pub(super) elapsed: u64,
    /// Existing action/movement cycle duration.
    pub(super) cycle: u64,
    /// Original source delay plus optional world-actor jitter, widened without source overflow.
    pub(super) delay:u64,
    /// Source delay/wrap policy already selected for this action.
    pub(super) looping: bool,
    /// Explicit fake-death opacity is scheduled by its separate lifecycle.
    pub(super) animated: bool,
}

impl Sample<'_> {
    /// Inspect deadlines only when requested, not on every normal sprite copy.
    pub(super) fn probe(&self) -> Probe {
        let next = self.animated.then(||if self.delay==u64::from(self.action.animation.delay) {next_frame_change(&self.action.animation,self.elapsed,self.cycle,self.looping)}else{next_frame_change_with_delay(&self.action.animation,self.elapsed,self.cycle,self.looping,self.delay)}).flatten();
        Probe {visual: self.visual, next}
    }
}

/* Released ctp2_source/ctp2_code/gfx/spritesys/UnitActor.cpp::Process/Draw and
 * Anim.cpp::GetFrame/GetNextPosition separate the source animation clock from
 * painting. Share this client's EXISTING directional frame_sample/action/alpha
 * logic before any SDL upload. A redraw probe must not call sample_inner and
 * allocate a new GPU frame merely to discover that it is not time to draw.
 * No sprite art, hotpoint, camera geometry, fog/authority or LDL rule changes.
 */
/// Samples exactly the existing source action and errors without native uploads.
pub(super) fn sample(
    group: &SpriteGroupAsset,
    sprite_id: u16,
    pose: ActorPose,
    duration: u64,
    enabled: bool,
    requested: Option<BattleSample>,
) -> Result<Option<Sample<'_>>, GameplayError> {
    let requested_action = requested.map(|request| request.action);
    let Some(action) = requested_action.map_or_else(|| action_for_pose(group, pose.moving), |index| {
        group.actions.iter().find(|action| action.action_index == index)
            .or_else(|| (index == 2_usize).then(|| action_for_pose(group, false)).flatten())
    }) else { return Ok(None); };
    let cycle = if requested.is_some() { u64::from(action.animation.playback_time).max(1_u64) }
        else if pose.moving { duration }
        else { move_duration(action.animation.playback_time, 5_i32, true) };
    let looping = requested_action.map_or(!pose.moving, |index| index == 2_usize)
        && action.animation.animation_type == 1_u16;
    /* Released gfx/spritesys/UnitActor.cpp::{GetAnim,AddIdle,Process},
     * Anim.cpp::GetNextPosition and action.cpp::GetSpriteFrame establish
     * occasional default-facing idle + image0 rest, not permanent look-around
     * in all travel facings. NoIdleJustDelay/missing idle art freeze image0;
     * a sequential idle ends on image0 without scheduling another clip.
     * GetAnim's0..1999ms per-actor delay is presentation-only and widened to
     * avoid source uint16 overflow. Battle View's separately requested actions
     * retain battleviewactor.cpp's own lifecycle. No art/LDL/scale changes.
     */
    let world_idle=requested.is_none()&&!pose.moving;
    let held=world_idle&&(!pose.facing.allows_idle()||action.action_index!=2_usize||(!looping&&pose.elapsed>=cycle));
    let elapsed=if enabled&&!held {pose.elapsed}else{0_u64};
    let delay=u64::from(action.animation.delay).saturating_add(if world_idle {u64::from(pose.idle_delay)}else{0_u64});
    let (sampled_frame,source_delta,source_alpha)=if delay==u64::from(action.animation.delay) {frame_sample(&action.animation,elapsed,cycle,looping)}else{frame_sample_with_delay(&action.animation,elapsed,cycle,looping,delay)};
    let opacity = requested.and_then(|request| request.opacity);
    let alpha = opacity.unwrap_or(source_alpha);
    let delta = if opacity.is_some() { (0_i32, 0_i32) } else { source_delta };
    let frame_number = if opacity.is_some() { 0_u16 } else { sampled_frame };
    let frame = action.frame_for_facing(pose.facing.stored(), frame_number).ok_or_else(|| {
        asset_error(format!("sprite {sprite_id} action {} lacks frame {frame_number}", action.action_index))
    })?;
    let visual = Visual {
        key: (sprite_id, action.action_index, frame.facing, frame.frame_index),
        size: (u32::from(frame.width), u32::from(frame.height)),
        hotpoint: frame.hotpoint,
        shield:group.shield_points.get(action.action_index).map_or((70_i32,10_i32),|points|points[0_usize]),
        flipped: pose.facing.flipped(),
        alpha,
        delta: (if pose.facing.flipped() { delta.0.saturating_neg() } else { delta.0 }, delta.1),
    };
    Ok(Some(Sample {frame, action, visual, elapsed, cycle,delay, looping, animated: enabled && !held && opacity.is_none()}))
}
