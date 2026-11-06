//! Reference-data tests may read originals; ALL materialization writes/locks stay in RAM.
use super::{native,model::{Stamp,Blob,Digest},store::Store};
use alloc::collections::BTreeMap;
use std::{fs::File,io::BufReader,path::{Path,PathBuf},sync::{Mutex,MutexGuard,OnceLock}};
/// Serial test transaction lease, never a filesystem lock file.
static LEASE:Mutex<()>=Mutex::new(());
/// Test-owned private output bytes; no directory/tempfile/write API is compiled here.
static FILES:OnceLock<Mutex<BTreeMap<PathBuf,Vec<u8>>>>=OnceLock::new();
/// Default test backend for existing read-only original-art comparison fixtures.
pub(super) struct Overlay;
/// Explicit RAM-only cache storage, shared across fixture threads.
fn files()->&'static Mutex<BTreeMap<PathBuf,Vec<u8>>> {FILES.get_or_init(||Mutex::new(BTreeMap::new()))}
impl Store for Overlay {
    type Source=BufReader<File>;
    type Lease=MutexGuard<'static,()>;
    fn stamp(&self,path:&Path)->Result<Stamp,String> {native::source_stamp(path)}
    fn open(&self,path:&Path)->Result<Self::Source,String> {native::source_reader(path)}
    fn read(&self,path:&Path)->Result<Option<Vec<u8>>,String> {files().lock().map(|files|files.get(path).cloned()).map_err(|error|error.to_string())}
    fn range(&self,path:&Path,blob:&Blob)->Result<Vec<u8>,String> {
        let start=usize::try_from(blob.offset).map_err(|error|error.to_string())?;let length=usize::try_from(blob.length).map_err(|error|error.to_string())?;
        let files=files().lock().map_err(|error|error.to_string())?;let bytes=files.get(path).ok_or("missing memory-only materialized bundle")?;let result=bytes.get(start..start.saturating_add(length)).map(<[u8]>::to_vec).ok_or_else(||"short memory-only materialized range".to_owned());drop(files);result
    }
    fn length(&self,path:&Path)->Result<Option<u64>,String> {files().lock().map_err(|error|error.to_string())?.get(path).map(|bytes|u64::try_from(bytes.len()).map_err(|error|error.to_string())).transpose()}
    fn write_atomic(&self,path:&Path,bytes:&[u8])->Result<(),String> {files().lock().map_err(|error|error.to_string())?.insert(path.to_path_buf(),bytes.to_vec());Ok(())}
    fn lock(&self,_path:&Path)->Result<Self::Lease,String> {LEASE.lock().map_err(|error|error.to_string())}
    fn verify(&self,path:&Path,blob:&Blob)->Result<bool,String> {Ok(files().lock().map_err(|error|error.to_string())?.get(path).is_some_and(|bytes|u64::try_from(bytes.len()).ok()==Some(blob.length)&&Digest::bytes(bytes)==blob.digest))}
}
