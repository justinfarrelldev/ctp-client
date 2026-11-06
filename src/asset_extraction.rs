//! Launch-time preparation of private original-asset bundles, once per completed ZFS.
//!
//! Raw sound/binary entries and canonical native RIM pixels share the same
//! per-archive durable receipt used by menus/gameplay. No original assets are
//! changed or packaged into the client; output belongs only to user data.
use crate::config::{GameInstallation,GameVersion};
use std::{error::Error,fmt::{Display,Formatter,Result as FmtResult},path::{Path,PathBuf}};
/// Complete original inventory/order, separate from transaction logic.
mod catalog;
/// Existing launcher-facing labels/logs/error categories.
mod messages;
/// Native/fileless transaction boundary.
mod operations;
/// Per-archive workflow, including partial-run recovery/progress/cancellation.
mod pipeline;
/// Fileless launch workflow regressions (old temporary-file writers were removed).
#[cfg(test)]
mod tests;
/// Describes a required ZFS archive relative to the installation root.
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct ArchiveDescriptor {
    /// Original relative archive location, never an output filename.
    pub relative_path:&'static str,
}
/// Logical original assets prepared during one archive operation.
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct ArchiveExtractionSummary {
    /// Source archive processed, left read-only.
    pub archive:PathBuf,
    /// Logical source assets newly materialized (raw+pixels share one private pack).
    pub files_written:usize,
    /// Original raw bytes newly materialized.
    pub bytes_written:u64,
    /// Logical original assets already completed and reused.
    pub files_skipped:usize,
    /// Original raw bytes reused without archive reingestion.
    pub bytes_skipped:u64,
}
/// Aggregated result of private launch preparation.
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct ExtractionOutcome {
    /// Application-private bundle root; never an installation path.
    pub destination_root:PathBuf,
    /// Summaries of visited/changed archives, not unchanged skipped siblings.
    pub archives:Vec<ArchiveExtractionSummary>,
    /// All requested archives already had matching complete receipts/output.
    pub already_up_to_date:bool,
    /// Requested full bundle integrity verification succeeded.
    pub verified:bool,
}
/// Original source and stable descriptor for one archive.
#[derive(Debug)]
pub struct ArchivePlan {
    /// Static source inventory record.
    pub descriptor:&'static ArchiveDescriptor,
    /// Original absolute archive location.
    pub source:PathBuf,
    /// Original logical parent retained for API/progress compatibility.
    pub relative_parent:PathBuf,
}
/// Preparation/integrity policy, independent of visual choices.
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct ExtractionSettings {
    /// Skip already-current archives; false revisits receipts but NEVER redecodes valid work.
    pub skip_if_up_to_date:bool,
    /// Verify actual private bundle bytes, not just original/output lengths.
    pub verify_integrity:bool,
}
impl Default for ExtractionSettings {fn default()->Self {Self{skip_if_up_to_date:true,verify_integrity:true}}}
/// Explicit progress callback cancellation.
#[derive(Debug,Clone,PartialEq,Eq)]
pub enum ProgressControl {
    /// Continue preparation.
    Continue,
    /// Abort with a caller-provided explanation; completed prior archives remain valid.
    Abort {message:String},
}
/// Existing discrete launcher progress envelope.
#[derive(Debug,Clone)]
pub struct ExtractionProgressEvent {
    /// Current source/cache stage.
    pub stage:ExtractionProgressStage,
}
/// Existing public progress stages; cache hits never invent per-entry ingestion.
#[derive(Debug,Clone)]
pub enum ExtractionProgressStage {
    /// Source inventory metadata is checked read-only.
    Validating {archive_count:usize},
    /// All complete private outputs satisfy the request.
    UpToDate,
    /// Conservative raw+native-RGBA storage estimate, without reparsing ZFS.
    DiskSpaceCheck {required_bytes:u64,available_bytes:u64,destination:PathBuf},
    /// Exact table count/bytes from the single first-ingest source open.
    ArchiveStarted {archive_index:usize,archive_total:usize,archive_path:PathBuf,entry_count:usize,expected_bytes:u64},
    /// One logical original entry completed before atomic archive publication.
    EntryProcessed {archive_index:usize,entry_index:usize,entry_total:usize,entry_name:String,entry_size:u64,written_bytes_total:u64,expected_total_bytes:u64},
    /// All newly visited archives now have durable independent receipts.
    Completed,
}
/// Existing typed errors remain available to launchers/integrations.
#[derive(Debug)]
pub enum ExtractionError {
    /// Missing/nonfile original archives, never silently replaced with cached foreign data.
    MissingArchives {missing:Vec<PathBuf>},
    /// Cannot resolve application-private output location.
    PathResolution {message:String},
    /// Native filesystem/stat operation failed.
    Io {path:PathBuf,source:std::io::Error},
    /// Original archive or its private materialization could not be prepared.
    Archive {path:PathBuf,message:String},
    /// Available private output space is insufficient.
    DiskSpace {destination:PathBuf,required_bytes:u64,available_bytes:u64},
    /// Explicit caller cancellation; previously completed archives are not rolled back.
    Aborted {message:String},
    /// Manifest persistence category retained for existing consumers.
    Manifest {path:PathBuf,message:String},
}
impl Display for ExtractionError {
    #[expect(clippy::pattern_type_mismatch,reason="Borrowed error fields remain available for formatting")]
    fn fmt(&self,f:&mut Formatter<'_>)->FmtResult {match self {
        Self::MissingArchives{missing}=>{let paths=missing.iter().map(|path|path.display().to_string()).collect::<Vec<_>>().join(", ");if missing.is_empty(){f.write_str("No archives were found for extraction")}else{write!(f,"Missing archives: {paths}")}},
        Self::PathResolution{message}=>write!(f,"Failed to resolve path: {message}"),
        Self::Io{path,source}=>write!(f,"I/O error at {}: {source}",path.display()),
        Self::Archive{path,message}=>write!(f,"Archive error for {}: {message}",path.display()),
        Self::DiskSpace{destination,required_bytes,available_bytes}=>write!(f,"Insufficient disk space at {} (required: {} bytes, available: {} bytes)",destination.display(),required_bytes,available_bytes),
        Self::Aborted{message}=>write!(f,"Extraction aborted: {message}"),
        Self::Manifest{path,message}=>write!(f,"Manifest error at {}: {message}",path.display()),
    }}
}
impl Error for ExtractionError {
    #[expect(clippy::pattern_type_mismatch,reason="Expose the borrowed underlying I/O source")]
    fn source(&self)->Option<&(dyn Error+'static)> {match self {Self::Io{source,..}=>Some(source),Self::MissingArchives{..}|Self::PathResolution{..}|Self::Archive{..}|Self::DiskSpace{..}|Self::Aborted{..}|Self::Manifest{..}=>None}}
}
/// Complete source archive inventory, including compatibility locations.
#[must_use]
pub const fn required_archives(version:GameVersion)->&'static[ArchiveDescriptor] {catalog::required(version)}
/// Stable private output path, shared by actual runtime image/audio consumers.
///
/// # Errors
/// Fails when platform application data/current-directory resolution is unavailable.
pub fn default_destination_root(installation:&GameInstallation)->Result<PathBuf,ExtractionError> {crate::archive_cache::default_root(&installation.path,match installation.version {GameVersion::CTP1=>"ctp1",GameVersion::CTP2=>"ctp2"}).map_err(|message|ExtractionError::PathResolution{message})}
/// Existing explicit first-preparation confirmation; no repeat prompt for current output.
#[must_use]
pub fn build_confirmation_prompt(destination:&Path,archive_count:usize,installation_name:&str)->String {format!("{installation_name} requires {archive_count} data archives to be copied before play.\n\nThe archives will be extracted to:\n{}\n\nOriginal installation files remain untouched.",destination.display())}
/// Existing discrete log/progress integration.
#[must_use]
pub fn log_extraction_progress(event:ExtractionProgressEvent)->ProgressControl {messages::progress(event)}
/// Existing safe error-dialog title/body mapping.
#[must_use]
pub fn describe_extraction_error(error:&ExtractionError)->(&'static str,String) {messages::describe(error)}
/// Delivers one progress event; only explicit Abort can interrupt preparation.
fn emit(progress:&mut Option<&mut dyn FnMut(ExtractionProgressEvent)->ProgressControl>,stage:ExtractionProgressStage)->Result<(),ExtractionError> {progress.as_deref_mut().map_or(Ok(()),|callback|match callback(ExtractionProgressEvent{stage}) {ProgressControl::Continue=>Ok(()),ProgressControl::Abort{message}=>Err(ExtractionError::Aborted{message})})}
/// Read-only original installation binding; transactions live in the common asset cache.
pub struct ArchiveExtractor<'installation> {
    /// Source installation, never modified by extraction/materialization.
    installation:&'installation GameInstallation,
}
impl<'installation> ArchiveExtractor<'installation> {
    /// Binds an original installation without I/O or cache writes.
    #[must_use]
    pub const fn new(installation:&'installation GameInstallation)->Self {Self{installation}}
    /// Validates metadata only, not repeated ZFS parsing.
    ///
    /// # Errors
    /// Reports every missing/nonfile original archive and malformed inventory parent.
    pub fn validate(&self)->Result<Vec<ArchivePlan>,ExtractionError> {self.validate_with(|path|std::fs::metadata(path).is_ok_and(|metadata|metadata.is_file()))}
    /// Injected validation seam; tests perform no OS reads/writes.
    fn validate_with(&self,exists:impl Fn(&Path)->bool)->Result<Vec<ArchivePlan>,ExtractionError> {
        let mut missing=Vec::new();let mut plans=Vec::new();for descriptor in required_archives(self.installation.version) {let source=self.installation.path.join(descriptor.relative_path);if exists(&source) {let relative_parent=Path::new(descriptor.relative_path).parent().ok_or_else(||ExtractionError::PathResolution{message:format!("Archive path missing parent directory: {}",descriptor.relative_path)})?.to_path_buf();plans.push(ArchivePlan{descriptor,source,relative_parent});}else{missing.push(source);}}
        if missing.is_empty() {Ok(plans)}else{Err(ExtractionError::MissingArchives{missing})}
    }
    /// Read-only complete-output inspection for suppressing repeated launcher prompts.
    ///
    /// # Errors
    /// Reports source validation/output I/O errors, never treating an error as success.
    pub fn is_up_to_date(&self,destination:&Path)->Result<bool,ExtractionError> {use operations::Archives;for plan in self.validate()? {if !operations::Native.current(&plan,destination,true)? {return Ok(false);}}Ok(true)}
    /// Prepares immutable private raw/native-RGBA assets with default integrity policy.
    ///
    /// # Errors
    /// Reports source/I/O/space/verification/receipt failures.
    pub fn extract(&self,destination:&Path)->Result<ExtractionOutcome,ExtractionError> {self.extract_with_settings(destination,ExtractionSettings::default(),None)}
    /// Prepares only missing/changed archives, preserving independent completed receipts.
    ///
    /// # Errors
    /// Reports source/I/O/space/verification/receipt failures or explicit caller abort.
    pub fn extract_with_settings(&self,destination:&Path,settings:ExtractionSettings,progress:Option<&mut dyn FnMut(ExtractionProgressEvent)->ProgressControl>)->Result<ExtractionOutcome,ExtractionError> {let plans=self.validate()?;pipeline::run(&plans,destination,settings,progress,&operations::Native)}
}
