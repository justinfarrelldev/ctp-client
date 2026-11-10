//! Idle lifecycle uses a presentation epoch, never the absolute session age or game RNG.
use super::ActorAnimations;
use crate::gameplay::{model::GameState,runtime::Camera};
#[test]
fn newly_received_actor_starts_idle_at_birth_not_in_the_middle_of_the_session_clip() {
    let after=GameState::new(12_u16,12_u16,1_u8,2_u64);let mut before=after.clone();before.units.clear();let mut actors=ActorAnimations::default();actors.begin_frame(1900_u64);actors.reconcile(&before,&after);let pose=actors.pose(&after.units[0_usize],&Camera::for_test_identity(),1000_u64);assert_eq!(pose.elapsed,0_u64,"new source actor begins its own idle clock, not1900ms into a shared endless look-around");
}
