//! Existing launcher diagnostics/progress, separate from archive I/O/transactions.
use super::{ExtractionError,ExtractionProgressEvent,ExtractionProgressStage,ProgressControl};
/// Logs exactly the existing discrete progress API; cache hits have no fake entries.
pub(super) fn progress(event:ExtractionProgressEvent)->ProgressControl {
    match event.stage {
        ExtractionProgressStage::Validating{archive_count}=>log::info!("Validating {archive_count} required data archives"),
        ExtractionProgressStage::UpToDate=>log::info!("Extracted game data is already up to date"),
        ExtractionProgressStage::DiskSpaceCheck{required_bytes,available_bytes,destination}=>log::info!("Disk space check for {}: {} bytes required, {} bytes available",destination.display(),required_bytes,available_bytes),
        ExtractionProgressStage::ArchiveStarted{archive_index,archive_total,archive_path,entry_count,expected_bytes}=>log::info!("Extracting archive {}/{}: {} ({} entries, {} bytes)",archive_index.saturating_add(1_usize),archive_total,archive_path.display(),entry_count,expected_bytes),
        ExtractionProgressStage::EntryProcessed{archive_index,entry_index,entry_total,entry_name,entry_size,written_bytes_total,expected_total_bytes}=>log::debug!("Archive {} entry {}/{} processed: {} ({} bytes, {} / {} total bytes)",archive_index.saturating_add(1_usize),entry_index.saturating_add(1_usize),entry_total,entry_name,entry_size,written_bytes_total,expected_total_bytes),
        ExtractionProgressStage::Completed=>log::info!("Game data extraction completed"),
    }ProgressControl::Continue
}
/// Retains user-facing error categories and paths, without raw asset bytes.
#[expect(clippy::pattern_type_mismatch,reason="Borrowed errors retain owned paths and source messages")]
pub(super) fn describe(error:&ExtractionError)->(&'static str,String) {
    match error {
        ExtractionError::MissingArchives{missing}=>{let mut body=String::from("The following archives could not be found:\n");for path in missing {body.push_str("• ");body.push_str(&path.display().to_string());body.push('\n');}body.push_str("\nVerify the installation path or reinstall the game.");("Game data missing",body)},
        ExtractionError::PathResolution{message}=>("Unable to prepare destination",message.clone()),
        ExtractionError::Io{path,source}=>("File system error",format!("Failed to access {}: {source}",path.display())),
        ExtractionError::Archive{path,message}=>("Archive extraction failed",format!("{message} ({})",path.display())),
        ExtractionError::DiskSpace{destination,required_bytes,available_bytes}=>("Not enough disk space",format!("Extraction requires {} bytes at {} but only {} bytes are available.",required_bytes,destination.display(),available_bytes)),
        ExtractionError::Aborted{message}=>("Extraction canceled",message.clone()),
        ExtractionError::Manifest{path,message}=>("Manifest persistence failed",format!("{} (path: {})",message,path.display())),
    }
}
