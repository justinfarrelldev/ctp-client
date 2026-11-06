//! Native read-only sources and atomic, locked application-private materialization.
use super::model::Stamp;
use std::{fs::{self,File},io::BufReader,path::Path,time::UNIX_EPOCH};
#[cfg(not(test))]
use super::{model::{Blob,Digest},store::Store};
#[cfg(not(test))]
use std::{fs::OpenOptions,io::{Read,Seek,SeekFrom,Write}};
/// Native disk boundary; test builds use a separate memory-output implementation.
#[cfg(not(test))]
pub(super) struct Disk;
/// Original input metadata never creates/modifies any installation path.
pub(super) fn source_stamp(path:&Path)->Result<Stamp,String> {
    let canonical=path.canonicalize().map_err(|error|format!("{}: {error}",path.display()))?;let metadata=fs::metadata(&canonical).map_err(|error|error.to_string())?;
    if !metadata.is_file() {return Err(format!("not an archive file: {}",path.display()));}
    let modified=metadata.modified().map_err(|error|error.to_string())?;let (duration,before_epoch)=match modified.duration_since(UNIX_EPOCH) {Ok(duration)=>(duration,false),Err(error)=>(error.duration(),true)};
    Ok(Stamp{source:canonical.as_os_str().as_encoded_bytes().to_vec(),length:metadata.len(),seconds:duration.as_secs(),nanos:duration.subsec_nanos(),before_epoch})
}
/// Opens only original sources; materialized data never reenters the ZFS decoder.
pub(super) fn source_reader(path:&Path)->Result<BufReader<File>,String> {log::debug!("First materialization reads original ZFS {}",path.display());File::open(path).map(BufReader::new).map_err(|error|format!("{}: {error}",path.display()))}
#[cfg(not(test))]
impl Store for Disk {
    type Source=BufReader<File>;
    type Lease=File;
    fn stamp(&self,path:&Path)->Result<Stamp,String> {source_stamp(path)}
    fn open(&self,path:&Path)->Result<Self::Source,String> {source_reader(path)}
    fn read(&self,path:&Path)->Result<Option<Vec<u8>>,String> {
        let Some(length)=self.length(path)? else{return Ok(None);};if length>16_u64*1024_u64*1024_u64 {return Err("unbounded archive receipt".to_owned());}
        fs::read(path).map(Some).map_err(|error|format!("{}: {error}",path.display()))
    }
    fn range(&self,path:&Path,blob:&Blob)->Result<Vec<u8>,String> {
        let mut file=File::open(path).map_err(|error|error.to_string())?;let length=file.metadata().map_err(|error|error.to_string())?.len();
        if blob.offset.checked_add(blob.length).is_none_or(|end|end>length) {return Err("cached archive range exceeds bundle bounds".to_owned());}
        let size=usize::try_from(blob.length).map_err(|error|error.to_string())?;let mut bytes=Vec::new();bytes.try_reserve_exact(size).map_err(|error|error.to_string())?;bytes.resize(size,0_u8);
        file.seek(SeekFrom::Start(blob.offset)).map_err(|error|error.to_string())?;file.read_exact(&mut bytes).map_err(|error|error.to_string())?;Ok(bytes)
    }
    fn length(&self,path:&Path)->Result<Option<u64>,String> {match fs::metadata(path) {Ok(metadata) if metadata.is_file()=>Ok(Some(metadata.len())),Ok(_)=>Err(format!("cache output is not a regular file: {}",path.display())),Err(error) if error.kind()==std::io::ErrorKind::NotFound=>Ok(None),Err(error)=>Err(format!("{}: {error}",path.display()))}}
    fn write_atomic(&self,path:&Path,bytes:&[u8])->Result<(),String> {
        let parent=path.parent().ok_or("missing private cache parent")?;fs::create_dir_all(parent).map_err(|error|error.to_string())?;
        // NamedTempFile uses exclusive unique creation in the SAME directory.
        // persist replaces atomically on both supported Windows and Linux paths;
        // source archive entry names never influence this generated destination.
        let mut temporary=tempfile::NamedTempFile::new_in(parent).map_err(|error|error.to_string())?;temporary.write_all(bytes).map_err(|error|error.to_string())?;temporary.as_file().sync_all().map_err(|error|error.to_string())?;
        temporary.persist(path).map_err(|error|error.to_string())?;
        #[cfg(unix)]
        {File::open(parent).and_then(|directory|directory.sync_all()).map_err(|error|error.to_string())?;}
        Ok(())
    }
    fn lock(&self,path:&Path)->Result<Self::Lease,String> {
        let parent=path.parent().ok_or("missing archive lease parent")?;fs::create_dir_all(parent).map_err(|error|error.to_string())?;
        let file=OpenOptions::new().read(true).write(true).create(true).truncate(false).open(path).map_err(|error|error.to_string())?;fs2::FileExt::lock_exclusive(&file).map_err(|error|error.to_string())?;Ok(file)
    }
    fn verify(&self,path:&Path,blob:&Blob)->Result<bool,String> {
        let file=match File::open(path) {Ok(file)=>file,Err(error) if error.kind()==std::io::ErrorKind::NotFound=>return Ok(false),Err(error)=>return Err(error.to_string())};
        if file.metadata().map_err(|error|error.to_string())?.len()!=blob.length||blob.offset!=0_u64 {return Ok(false);}
        let mut reader=BufReader::new(file);let mut digest=Digest::default();let mut chunk=vec![0_u8;64_usize*1024_usize];loop {let count=reader.read(&mut chunk).map_err(|error|error.to_string())?;if count==0_usize {break;}digest.update(&chunk[..count]);}Ok(digest.value()==blob.digest)
    }
}
