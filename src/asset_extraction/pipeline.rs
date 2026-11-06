//! One workflow over independent completed archive transactions, never a whole-cache retry.
use super::{ArchivePlan,ArchiveExtractionSummary,ExtractionOutcome,ExtractionSettings,ExtractionProgressEvent,ExtractionProgressStage,ProgressControl,ExtractionError,emit,operations::Archives};
use crate::archive_cache::Progress;
use std::path::Path;
/// Validates/caches per archive; successful receipts survive all later failures/cancellation.
pub(super) fn run(plans:&[ArchivePlan],destination:&Path,settings:ExtractionSettings,mut progress:Option<&mut dyn FnMut(ExtractionProgressEvent)->ProgressControl>,archives:&impl Archives)->Result<ExtractionOutcome,ExtractionError> {
    if destination.as_os_str().is_empty() {return Err(ExtractionError::PathResolution{message:"Destination root cannot be empty".to_owned()});}
    emit(&mut progress,ExtractionProgressStage::Validating{archive_count:plans.len()})?;
    let mut needed=Vec::new();
    for (index,plan) in plans.iter().enumerate() {let current=archives.current(plan,destination,settings.verify_integrity)?;if !current||!settings.skip_if_up_to_date {needed.push(index);}}
    if needed.is_empty() {emit(&mut progress,ExtractionProgressStage::UpToDate)?;return Ok(ExtractionOutcome{destination_root:destination.to_path_buf(),archives:Vec::new(),already_up_to_date:true,verified:settings.verify_integrity});}
    // Original RIM16->RGBA32 is at most2x the original raw image bytes; keeping
    // raw+RGBA plus10% bounds first materialization without a second ZFS parse.
    // This is a storage estimate, not a lowered raster size or output-art scale.
    let estimate=needed.iter().try_fold(0_u64,|total,index|archives.bytes(&plans[*index]).map(|bytes|total.saturating_add(bytes.saturating_mul(3_u64))))?;
    let required=estimate.saturating_add(estimate.checked_div(10_u64).unwrap_or(0_u64));let available=archives.available(destination)?;
    if available<required {return Err(ExtractionError::DiskSpace{destination:destination.to_path_buf(),required_bytes:required,available_bytes:available});}
    emit(&mut progress,ExtractionProgressStage::DiskSpaceCheck{required_bytes:required,available_bytes:available,destination:destination.to_path_buf()})?;
    let mut outcome=ExtractionOutcome{destination_root:destination.to_path_buf(),archives:Vec::new(),already_up_to_date:false,verified:settings.verify_integrity};let mut cumulative=0_u64;
    for index in needed {
        let plan=&plans[index];let mut cancelled=None;
        let mut notify=|stage:Progress<'_>| {
            let stage=match stage {
                Progress::Started{entries,bytes}=>ExtractionProgressStage::ArchiveStarted{archive_index:index,archive_total:plans.len(),archive_path:plan.source.clone(),entry_count:entries,expected_bytes:bytes},
                Progress::Entry{name,index:entry_index,entries,bytes}=>{cumulative=cumulative.saturating_add(bytes);ExtractionProgressStage::EntryProcessed{archive_index:index,entry_index,entry_total:entries,entry_name:name.to_owned(),entry_size:bytes,written_bytes_total:cumulative,expected_total_bytes:estimate}},
            };
            emit(&mut progress,stage).map_err(|error|{let message=error.to_string();cancelled=Some(error);message})
        };
        let summary=archives.prepare(plan,destination,settings.verify_integrity,&mut notify).map_err(|error|cancelled.unwrap_or(error))?;
        outcome.verified&=summary.verified;
        outcome.archives.push(ArchiveExtractionSummary{archive:plan.source.clone(),files_written:if summary.reused {0_usize}else{summary.entries},bytes_written:if summary.reused {0_u64}else{summary.bytes},files_skipped:if summary.reused {summary.entries}else{0_usize},bytes_skipped:if summary.reused {summary.bytes}else{0_u64}});
    }
    emit(&mut progress,ExtractionProgressStage::Completed)?;Ok(outcome)
}
