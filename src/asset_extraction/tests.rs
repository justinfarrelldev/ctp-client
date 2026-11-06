//! Complete fileless launcher workflow: no TempDir/File/fs writes or real service calls.
use super::{ArchiveExtractor,ArchivePlan,ExtractionError,ExtractionProgressEvent,ExtractionProgressStage,ExtractionSettings,ProgressControl,default_destination_root,pipeline,operations::Archives};
use crate::{archive_cache::{Progress,Summary},config::{GameInstallation,GameVersion}};
use alloc::{collections::BTreeSet,rc::Rc};
use core::cell::RefCell;
use std::path::{Path,PathBuf};
/// Injected completed-archive records, matching the core's separate durable transactions.
#[derive(Default,Clone)]
struct Fake {
    /// Only explicitly persisted fake records survive a simulated restart.
    state:Rc<RefCell<State>>,
}
/// No native I/O reachable from any workflow test.
#[derive(Default,Clone)]
struct State {
    /// Per-archive independent completed markers.
    completed:BTreeSet<PathBuf>,
    /// Actual new first-ingest operations, not repeated receipt inspection.
    ingested:Vec<PathBuf>,
    /// Visited prepare operations, including explicit skip=false receipt visits.
    prepared:Vec<PathBuf>,
    /// Optional fully injected disk capacity.
    available:Option<u64>,
}
impl Archives for Fake {
    fn current(&self,plan:&ArchivePlan,_destination:&Path,_verify:bool)->Result<bool,ExtractionError> {Ok(self.state.borrow().completed.contains(&plan.source))}
    fn prepare(&self,plan:&ArchivePlan,_destination:&Path,verify:bool,progress:&mut dyn FnMut(Progress<'_>)->Result<(),String>)->Result<Summary,ExtractionError> {
        self.state.borrow_mut().prepared.push(plan.source.clone());let reused=self.state.borrow().completed.contains(&plan.source);
        if !reused {
            progress(Progress::Started{entries:1_usize,bytes:7_u64}).and_then(|()|progress(Progress::Entry{name:"payload.bin",index:0_usize,entries:1_usize,bytes:7_u64})).map_err(|message|ExtractionError::Archive{path:plan.source.clone(),message})?;
            self.state.borrow_mut().completed.insert(plan.source.clone());self.state.borrow_mut().ingested.push(plan.source.clone());
        }
        Ok(Summary{entries:1_usize,bytes:7_u64,reused,verified:verify})
    }
    fn bytes(&self,_plan:&ArchivePlan)->Result<u64,ExtractionError> {Ok(128_u64)}
    fn available(&self,_destination:&Path)->Result<u64,ExtractionError> {Ok(self.state.borrow().available.unwrap_or(u64::MAX))}
}
/// Stable nonexistent paths: all archive presence answers are injected.
fn installation(version:GameVersion)->GameInstallation {GameInstallation::new(PathBuf::from("/mock/ctp"),version,"Original display name".to_owned(),None)}
/// All source plans come from the unchanged actual inventory, no temporary directories.
fn plans(installation:&GameInstallation)->Vec<ArchivePlan> {ArchiveExtractor::new(installation).validate_with(|_|true).expect("mock source metadata")}
#[test]
fn source_validation_reports_all_missing_archives_without_touching_files() {
    let installation=installation(GameVersion::CTP2);let extractor=ArchiveExtractor::new(&installation);let error=extractor.validate_with(|_|false).expect_err("mock missing");assert!(matches!(error,ExtractionError::MissingArchives {missing} if missing.len()==10_usize),"all CTP2 source archives are required");assert_eq!(plans(&installation).len(),10_usize,"default/localized555/565 sources stay separate");
}
#[test]
fn independent_completed_archives_skip_ingestion_after_restart_or_partial_changes() {
    let installation=installation(GameVersion::CTP2);let plans=plans(&installation);let fake=Fake::default();let root=Path::new("/mock/private-output");
    let first=pipeline::run(&plans,root,ExtractionSettings::default(),None,&fake).expect("first preparation");assert_eq!(first.archives.len(),10_usize,"complete inventory materialized");assert!(first.verified&&!first.already_up_to_date,"new outputs verified");assert!(first.archives.iter().all(|archive|archive.files_written==1_usize&&archive.bytes_written==7_u64),"logical original counts retained");
    let restarted=Fake{state:Rc::new(RefCell::new(fake.state.borrow().clone()))};let mut stages=Vec::new();let mut progress=|event:ExtractionProgressEvent|{stages.push(event.stage);ProgressControl::Continue};let repeat=pipeline::run(&plans,root,ExtractionSettings::default(),Some(&mut progress),&restarted).expect("restart reuse");assert!(repeat.already_up_to_date&&repeat.archives.is_empty(),"no archive prepare/parse is needed");assert!(stages.iter().any(|stage|matches!(stage,&ExtractionProgressStage::UpToDate)),"existing cache-hit UI stage remains exact");
    restarted.state.borrow_mut().completed.remove(&plans[3_usize].source);let changed=pipeline::run(&plans,root,ExtractionSettings::default(),None,&restarted).expect("one changed archive");assert_eq!(changed.archives.len(),1_usize,"only changed archive gets processed");assert_eq!(changed.archives[0_usize].archive,plans[3_usize].source,"exact default565 identity, not an identically named localized sibling");assert_eq!(restarted.state.borrow().ingested.len(),11_usize,"no installation-wide re-ingestion");
}
#[test]
fn cancellation_preserves_earlier_complete_archive_and_returns_the_typed_abort() {
    let installation=installation(GameVersion::CTP2);let plans=plans(&installation);let fake=Fake::default();let mut progress=|event:ExtractionProgressEvent|match event.stage {ExtractionProgressStage::ArchiveStarted{archive_index:1_usize,..}=>ProgressControl::Abort{message:"explicit user stop".to_owned()},ExtractionProgressStage::Validating{..}|ExtractionProgressStage::UpToDate|ExtractionProgressStage::DiskSpaceCheck{..}|ExtractionProgressStage::ArchiveStarted{..}|ExtractionProgressStage::EntryProcessed{..}|ExtractionProgressStage::Completed=>ProgressControl::Continue};
    let error=pipeline::run(&plans,Path::new("/mock/private"),ExtractionSettings::default(),Some(&mut progress),&fake).expect_err("explicit abort");assert!(matches!(error,ExtractionError::Aborted{message} if message=="explicit user stop"),"callback cancellation is not misreported as a source archive failure");assert_eq!(fake.state.borrow().completed.len(),1_usize,"earlier receipt survives");pipeline::run(&plans,Path::new("/mock/private"),ExtractionSettings::default(),None,&fake).expect("resume");assert_eq!(fake.state.borrow().ingested.len(),10_usize,"first completed archive does not run twice");
}
#[test]
fn forced_receipt_visit_does_not_redecode_completed_work_and_space_failure_is_inert() {
    let installation=installation(GameVersion::CTP2);let plans=plans(&installation);let fake=Fake::default();let root=Path::new("/mock/private");fake.state.borrow_mut().available=Some(0_u64);assert!(matches!(pipeline::run(&plans,root,ExtractionSettings::default(),None,&fake),Err(ExtractionError::DiskSpace{..})),"exact injected disk failure");assert!(fake.state.borrow().ingested.is_empty(),"insufficient output capacity cannot begin ingestion");fake.state.borrow_mut().available=None;pipeline::run(&plans,root,ExtractionSettings::default(),None,&fake).expect("first");let forced=pipeline::run(&plans,root,ExtractionSettings{skip_if_up_to_date:false,verify_integrity:false},None,&fake).expect("explicit receipt visits");assert_eq!(forced.archives.len(),10_usize,"requested visit retained");assert!(forced.archives.iter().all(|archive|archive.files_written==0_usize&&archive.files_skipped==1_usize&&archive.bytes_skipped==7_u64),"valid completed archive is never re-ingested just to skip identical data");assert_eq!(fake.state.borrow().ingested.len(),10_usize,"only initial decode work");
}
#[test]
fn private_destination_is_stable_across_display_rename_and_empty_destinations_fail() {
    let original=installation(GameVersion::CTP2);let mut renamed=installation(GameVersion::CTP2);renamed.display_name="Renamed installation".to_owned();assert_eq!(default_destination_root(&original).expect("private directory"),default_destination_root(&renamed).expect("renamed private directory"),"editing a UI label must not trigger whole-archive image re-ingestion");let fake=Fake::default();assert!(matches!(pipeline::run(&plans(&original),Path::new(""),ExtractionSettings::default(),None,&fake),Err(ExtractionError::PathResolution{..})),"empty destination rejected before any operation");assert!(fake.state.borrow().prepared.is_empty(),"invalid path has no storage work");
}
