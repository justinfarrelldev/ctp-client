//! Non-ABA session font identities, without raw pointers or process-global registries.
use alloc::rc::{Rc,Weak};

/// Replaced whenever a loaded font's raster-affecting style/hinting changes.
#[derive(Default)]
pub(in crate::gameplay::runtime) struct Epoch(Rc<()>);
impl Epoch {
    /// The weak allocation stays unique while any layer retains its old key.
    pub(in crate::gameplay::runtime) fn stamp(&self)->Stamp {Stamp(Rc::downgrade(&self.0))}
}
/// A non-owning immutable font epoch; it cannot keep `SDL_ttf` resources alive.
#[derive(Clone)]
pub(in crate::gameplay::runtime) struct Stamp(Weak<()>);
impl PartialEq for Stamp {
    fn eq(&self,other:&Self)->bool {self.0.ptr_eq(&other.0)}
}
impl Eq for Stamp {}

#[cfg(test)]
mod tests {
    use super::Epoch;
    #[test]
    fn expired_or_changed_font_epoch_never_aliases_a_new_font() {
        let mut owner=Epoch::default();let original=owner.stamp();
        assert!(original==owner.stamp(),"unchanged font epoch is stable");
        owner=Epoch::default();assert!(original!=owner.stamp(),"font mutation invalidates");
        drop(owner);let replacement=Epoch::default();
        assert!(original!=replacement.stamp(),"old weak key prevents pointer ABA after native font destruction");
    }
}
