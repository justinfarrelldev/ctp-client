//! Native I/O is isolated behind the complete launcher-workflow mock boundary.
use super::{ArchivePlan,ExtractionError};
use crate::archive_cache::{Progress,Summary};
use std::path::Path;
use sysinfo::Disks;
/// Real/cache operations; focused workflow tests use only inert in-memory answers.
pub(super) trait Archives {
    /// Valid existing independent completed receipt/output, without opening its ZFS.
    fn current(&self,plan:&ArchivePlan,destination:&Path,verify:bool)->Result<bool,ExtractionError>;
    /// Prepare exactly one archive using the common once-per-archive pipeline.
    fn prepare(&self,plan:&ArchivePlan,destination:&Path,verify:bool,progress:&mut dyn FnMut(Progress<'_>)->Result<(),String>)->Result<Summary,ExtractionError>;
    /// Source-size upper bound without parsing the archive table a second time.
    fn bytes(&self,plan:&ArchivePlan)->Result<u64,ExtractionError>;
    /// Native available space or a fully injected test value.
    fn available(&self,destination:&Path)->Result<u64,ExtractionError>;
}
/// Launcher implementation shares exactly the menu/gameplay/audio cache, not old raw copies.
pub(super) struct Native;
impl Archives for Native {
    fn current(&self,plan:&ArchivePlan,destination:&Path,verify:bool)->Result<bool,ExtractionError> {crate::archive_cache::current(&plan.source,destination,verify).map_err(|message|ExtractionError::Archive{path:plan.source.clone(),message})}
    fn prepare(&self,plan:&ArchivePlan,destination:&Path,verify:bool,progress:&mut dyn FnMut(Progress<'_>)->Result<(),String>)->Result<Summary,ExtractionError> {crate::archive_cache::prepare(&plan.source,destination,verify,progress).map_err(|message|ExtractionError::Archive{path:plan.source.clone(),message})}
    fn bytes(&self,plan:&ArchivePlan)->Result<u64,ExtractionError> {std::fs::metadata(&plan.source).map(|metadata|metadata.len()).map_err(|source|ExtractionError::Io{path:plan.source.clone(),source})}
    fn available(&self,destination:&Path)->Result<u64,ExtractionError> {
        let absolute=destination.canonicalize().unwrap_or_else(|_|destination.to_path_buf());let disks=Disks::new_with_refreshed_list();let mut selected=None;let mut length=0_usize;
        for disk in &disks {let mount=disk.mount_point();if absolute.starts_with(mount)&&mount.components().count()>=length {length=mount.components().count();selected=Some(disk.available_space());}}
        Ok(space(selected,destination))
    }
}
/// Unknown mount data is distinct from a known, completely full disk.
fn space(selected:Option<u64>,destination:&Path)->u64 {selected.unwrap_or_else(||{log::warn!("Unable to determine available disk space for {}; continuing extraction",destination.display());u64::MAX})}
/// Pure disk-boundary regression: no filesystem/disk enumeration in the test.
#[cfg(test)]
mod tests {
    use super::space;
    use std::path::Path;
    #[test]
    fn known_full_disk_is_not_treated_as_unknown_unlimited_capacity() {assert_eq!(space(Some(0_u64),Path::new("/mock/private")),0_u64,"known zero capacity must prevent first ingestion");assert_eq!(space(Some(128_u64),Path::new("/mock/private")),128_u64,"actual availability retained");assert_eq!(space(None,Path::new("/mock/private")),u64::MAX,"only genuinely unknown mounts use existing fallback");}
}
