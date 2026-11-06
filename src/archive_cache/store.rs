//! Complete archive/cache I/O seam: all writes, locks, reads and stats are injectable.
use super::model::{Stamp,Blob,Digest};
use std::{io::{Read,Seek},path::Path};
/// Accurate fileless mocks implement exactly the production storage operations.
pub(super) trait Store {
    /// Seekable original archive; deliberately permits short reads in regressions.
    type Source:Read+Seek;
    /// RAII exclusive cross-process archive lease (inert for isolated memory mocks).
    type Lease;
    /// Source identity or an explicit I/O error; missing sources never alias cached data.
    fn stamp(&self,path:&Path)->Result<Stamp,String>;
    /// Opens original bytes read-only, counted separately from materialized bundle reads.
    fn open(&self,path:&Path)->Result<Self::Source,String>;
    /// Reads a small receipt, None only when absent.
    fn read(&self,path:&Path)->Result<Option<Vec<u8>>,String>;
    /// Reads exactly one checked range; source decode is never a cache-read fallback.
    fn range(&self,path:&Path,blob:&Blob)->Result<Vec<u8>,String>;
    /// Output length or None for missing materialization.
    fn length(&self,path:&Path)->Result<Option<u64>,String>;
    /// Atomically replaces an application-owned file, never a source installation.
    fn write_atomic(&self,path:&Path,bytes:&[u8])->Result<(),String>;
    /// Serializes one archive transaction across processes/threads.
    fn lock(&self,path:&Path)->Result<Self::Lease,String>;
    /// Full output verification without opening/reparsing original ZFS bytes.
    fn verify(&self,path:&Path,blob:&Blob)->Result<bool,String> {
        let Some(bytes)=self.read(path)? else{return Ok(false);};
        Ok(u64::try_from(bytes.len()).ok()==Some(blob.length)&&Digest::bytes(&bytes)==blob.digest)
    }
}
