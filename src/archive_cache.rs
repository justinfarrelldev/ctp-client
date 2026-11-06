//! Private once-per-completed-archive materialization, not frame/session ZFS decoding.
use alloc::{collections::BTreeMap,rc::Rc};
use core::cell::RefCell;
use std::{path::{Path,PathBuf},thread_local};
use store::Store;
/// Persisted immutable source/output receipts.
mod model;
/// Native and mocked storage share this complete I/O boundary.
mod store;
/// One-archive transaction and restart-safe reuse.
mod engine;
/// Checked original packed-source and canonical pixel codecs.
mod codec;
/// Read-only original sources plus durable production output (writes excluded from tests).
mod native;
/// All test materialization output is RAM-only, including original-art fixtures.
#[cfg(test)]
mod overlay;
/// Authored in-memory archives and storage; no test filesystem writes.
#[cfg(test)]
mod tests;
/// Actual first-ingest progress, never repeated archive reads on a cache hit.
pub enum Progress<'entry> {
    /// The source table was read once; entry counts/bytes are exact.
    Started {
        /// Logical original asset count.
        entries:usize,
        /// Exact raw payload bytes in this archive.
        bytes:u64,
    },
    /// Native pixels/raw bytes completed in memory, before final atomic publication.
    Entry {
        /// Original name for display/lookup, never an output path.
        name:&'entry str,
        /// Zero-based original table position.
        index:usize,
        /// Exact original table entry count.
        entries:usize,
        /// Exact original payload bytes for this entry.
        bytes:u64,
    },
}
/// Public-to-crate result contains logical asset counts, not internal receipt ownership.
pub struct Summary {
    /// Original asset-entry count (one packed private output is an implementation detail).
    pub(crate) entries:usize,
    /// Original raw bytes, not a lower-resolution/converted pixel estimate.
    pub(crate) bytes:u64,
    /// This call performed no original archive open/parse/conversion.
    pub(crate) reused:bool,
    /// Full packed output integrity was verified, not just source timestamp equality.
    pub(crate) verified:bool,
}
/// Canonical original samples; consumers retain their EXISTING chroma/expansion choices.
pub struct Raster {
    /// Exact source width.
    pub(crate) width:u32,
    /// Exact source height.
    pub(crate) height:u32,
    /// Original RGB565 versus555 marker.
    pub(crate) six_bit_green:bool,
    /// Row-major unexpanded RGBA, never resampled/reduced.
    pub(crate) data:Vec<u8>,
}
/// One current immutable metadata owner per archive, not a cache of source file handles.
struct Cached {
    /// Complete independent transaction; no source reader/SDL/font/server state.
    prepared:Rc<engine::Prepared>,
    /// A later verify request upgrades earlier length-only preparation.
    verified:bool,
}
thread_local! {
    /// Native rendering/audio normally share one UI thread; filesystem leases also
    /// deduplicate first ingestion across other threads/processes and restarts.
    static MEMO:RefCell<BTreeMap<PathBuf,Cached>>=const {RefCell::new(BTreeMap::new())};
}
/// Select actual durable private output only in non-test builds.
#[cfg(not(test))]
const fn storage()->native::Disk {native::Disk}
/// Even existing installed-art reference tests cannot write a real cache/tempfile.
#[cfg(test)]
const fn storage()->overlay::Overlay {overlay::Overlay}
/// Stable installation cache directory, independent of editable installation display names.
pub fn default_root(installation:&Path,version:&str)->Result<PathBuf,String> {
    let canonical=installation.canonicalize().or_else(|_|std::env::current_dir().map(|current|current.join(installation))).map_err(|error|error.to_string())?;
    let base=dirs::data_dir().ok_or("unable to determine private asset data directory")?;
    Ok(base.join("ctp-client").join("assets-v2").join(version).join(format!("{:016x}",model::Digest::bytes(canonical.as_os_str().as_encoded_bytes()))))
}
/// Restart-aware private output inspection performs no source open, writes or confirmation.
pub fn current(source:&Path,destination:&Path,verify:bool)->Result<bool,String> {
    let storage=storage();let stamp=storage.stamp(source)?;let directory=engine::directory(destination,&stamp);
    let Some(receipt)=engine::completed(&storage,&stamp,&directory,verify)? else{MEMO.with(|memo|memo.borrow_mut().remove(&directory));return Ok(false);};
    let prepared=Rc::new(engine::Prepared{receipt,directory:directory.clone(),reused:true});
    MEMO.with(|memo|memo.borrow_mut().insert(directory,Cached{prepared,verified:verify}));Ok(true)
}
/// Shared launcher/menu/gameplay/audio transaction; only this path ingests original ZFS.
pub fn prepare(source:&Path,destination:&Path,verify:bool,progress:impl FnMut(Progress<'_>)->Result<(),String>)->Result<Summary,String> {
    let (prepared,reused)=shared(source,destination,verify,progress)?;
    Ok(Summary {entries:prepared.receipt.entries.len(),bytes:prepared.receipt.entries.iter().map(|entry|entry.raw.length).sum(),reused,verified:verify})
}
/// Uses immutable metadata only under the exact current source stamp and verify promise.
fn shared(source:&Path,destination:&Path,verify:bool,progress:impl FnMut(Progress<'_>)->Result<(),String>)->Result<(Rc<engine::Prepared>,bool),String> {shared_using(&storage(),source,destination,verify,progress)}
/// Same process/session metadata policy under a fully injected fileless storage owner.
fn shared_using(storage:&impl Store,source:&Path,destination:&Path,verify:bool,progress:impl FnMut(Progress<'_>)->Result<(),String>)->Result<(Rc<engine::Prepared>,bool),String> {
    let stamp=storage.stamp(source)?;let directory=engine::directory(destination,&stamp);
    let cached=MEMO.with(|memo|memo.borrow().get(&directory).filter(|cached|cached.prepared.receipt.stamp==stamp&&(!verify||cached.verified)).map(|cached|Rc::clone(&cached.prepared)));
    if let Some(cached)=cached {return Ok((cached,true));}
    let prepared=engine::prepare_progress(storage,source,destination,verify,progress)?;let reused=prepared.reused;let prepared=Rc::new(prepared);
    MEMO.with(|memo|memo.borrow_mut().insert(directory,Cached{prepared:Rc::clone(&prepared),verified:verify}));Ok((prepared,reused))
}
/// Loads canonical native RIM pixels without reopening/parsing/decoding its source archive.
pub fn image(installation:&Path,archive:&str,name:&str)->Result<Raster,String> {
    let source=installation.join(archive);let root=default_root(installation,"ctp2")?;
    let (entry,bytes)=read(&source,&root,name,true)?;let image=entry.image.ok_or_else(||entry.image_error.unwrap_or_else(||format!("not a RIM image: {name}")))?;
    Ok(Raster{width:image.width,height:image.height,six_bit_green:image.six_bit_green,data:bytes})
}
/// Loads original WAV/other raw bytes from the same completed archive bundle.
pub fn raw(installation:&Path,archive:&str,name:&str)->Result<(String,Vec<u8>),String> {read(&installation.join(archive),&default_root(installation,"ctp2")?,name,false).map(|loaded|(loaded.0.name,loaded.1))}
/// Checks every requested immutable range and repairs a corrupt private bundle once.
fn read(source:&Path,root:&Path,name:&str,image:bool)->Result<(model::Entry,Vec<u8>),String> {read_using(&storage(),source,root,name,image)}
/// Identical menu/gameplay/audio read/repair logic, entirely injectable in regressions.
fn read_using(storage:&impl Store,source:&Path,root:&Path,name:&str,image:bool)->Result<(model::Entry,Vec<u8>),String> {
    for attempt in 0_u8..2_u8 {
        let (prepared,_reused)=shared_using(storage,source,root,true,|_|Ok(()))?;
        let entry=prepared.receipt.entries.iter().find(|entry|entry.name.eq_ignore_ascii_case(name)).ok_or_else(||format!("{name} was not found in {}",source.display()))?;
        let blob=if image {&entry.image.as_ref().ok_or_else(||entry.image_error.clone().unwrap_or_else(||format!("not a RIM image: {name}")))?.pixels}else{&entry.raw};
        let loaded=storage.range(&prepared.directory.join(engine::BUNDLE),blob).and_then(|bytes|if u64::try_from(bytes.len()).ok()==Some(blob.length)&&model::Digest::bytes(&bytes)==blob.digest {Ok(bytes)}else{Err("cached asset range failed integrity".to_owned())});
        match loaded {Ok(bytes)=>return Ok((entry.clone(),bytes)),Err(error)=>{MEMO.with(|memo|memo.borrow_mut().remove(&prepared.directory));if attempt==1_u8 {return Err(error);}}}
    }
    Err("materialized asset repair exhausted".to_owned())
}
