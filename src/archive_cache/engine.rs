//! A completed archive is its own transaction, unaffected by sibling archives.
use super::{codec,Progress,model::{Receipt,VERSION,Blob,Digest,Entry,Image,Stamp},store::Store};
use std::path::{Path,PathBuf};
/// One atomic bundle for all raw assets/native RGBA; no per-image fsync/file storm.
pub(super) const BUNDLE:&str="assets.bin";
/// Last atomic publication marks this archive alone as complete.
pub(super) const RECEIPT:&str="receipt.json";
/// Prevent untrusted archive tables from causing unbounded materialization memory.
const MAX_BUNDLE:usize=1024_usize*1024_usize*1024_usize;
/// Completed independent materialization, not a whole-installation equality guess.
pub(super) struct Prepared {
    /// Validated immutable output description.
    pub(super) receipt:Receipt,
    /// Separate per-archive namespace, including555/565/localized source paths.
    pub(super) directory:PathBuf,
    /// True only when no original archive ingest was performed.
    pub(super) reused:bool,
}
/// Root identity is checked in the receipt too: filename hashes are not authority.
pub(super) fn directory(root:&Path,stamp:&Stamp)->PathBuf {root.join(format!("{:016x}",Digest::bytes(&stamp.source)))}
/// Pure structural validation never trusts persisted range/dimension/path instructions.
fn sound(receipt:&Receipt)->bool {
    let range=|blob:&Blob|blob.offset.checked_add(blob.length).is_some_and(|end|end<=receipt.bundle.length);
    receipt.version==VERSION&&receipt.bundle.offset==0_u64&&receipt.entries.iter().all(|entry|range(&entry.raw)&&entry.image.as_ref().is_none_or(|image|image.width>0_u32&&image.height>0_u32&&u64::from(image.width).checked_mul(u64::from(image.height)).and_then(|pixels|pixels.checked_mul(4_u64))==Some(image.pixels.length)&&range(&image.pixels)&&entry.image_error.is_none()))
}
/// Reads private output receipts only, never parses/reopens the source archive.
pub(super) fn completed(storage:&impl Store,stamp:&Stamp,directory:&Path,verify:bool)->Result<Option<Receipt>,String> {
    let Some(bytes)=storage.read(&directory.join(RECEIPT))? else{return Ok(None);};
    let Ok(receipt)=serde_json::from_slice::<Receipt>(&bytes) else{return Ok(None);};
    if receipt.stamp!=*stamp||!sound(&receipt)||storage.length(&directory.join(BUNDLE))?!=Some(receipt.bundle.length) {return Ok(None);}
    if verify&&!storage.verify(&directory.join(BUNDLE),&receipt.bundle)? {return Ok(None);}
    Ok(Some(receipt))
}
/// Ensures one archive; complete prior work survives cancellation/failure elsewhere.
#[cfg(test)]
pub(super) fn prepare(storage:&impl Store,source:&Path,destination:&Path)->Result<Prepared,String> {prepare_progress(storage,source,destination,true,|_|Ok(()))}
/// One transaction, with injectable progress and no write before all source entries finish.
pub(super) fn prepare_progress(storage:&impl Store,source:&Path,destination:&Path,verify:bool,mut progress:impl FnMut(Progress<'_>)->Result<(),String>)->Result<Prepared,String> {
    let stamp=storage.stamp(source)?;let directory=directory(destination,&stamp);
    let _lease=storage.lock(&directory.join("archive.lock"))?;
    if let Some(receipt)=completed(storage,&stamp,&directory,verify)? {return Ok(Prepared{receipt,directory,reused:true});}
    let mut reader=storage.open(source)?;let entries=codec::entries(&mut reader,stamp.length)?;
    let total=entries.iter().try_fold(0_u64,|sum,entry|sum.checked_add(u64::try_from(entry.size).map_err(|error|error.to_string())?).ok_or_else(||"archive byte count overflow".to_owned()))?;
    progress(Progress::Started {entries:entries.len(),bytes:total})?;
    let mut bundle=Vec::new();let mut materialized=Vec::with_capacity(entries.len());
    for (index,entry) in entries.iter().enumerate() {
        let raw=codec::raw(&mut reader,entry)?;let blob=append(&mut bundle,&raw)?;
        let (image,image_error)=if Path::new(&entry.name).extension().is_some_and(|extension|extension.eq_ignore_ascii_case("rim")) {
            match codec::image(&raw) {
                Ok(raster)=> {let pixels=append(&mut bundle,&raster.data)?;(Some(Image{width:raster.width,height:raster.height,six_bit_green:raster.six_bit_green,pixels}),None)},
                Err(error)=>(None,Some(error)),
            }
        }else{(None,None)};
        materialized.push(Entry{name:entry.name.clone(),raw:blob,image,image_error});
        progress(Progress::Entry{name:&entry.name,index,entries:entries.len(),bytes:u64::try_from(entry.size).map_err(|error|error.to_string())?})?;
    }
    if storage.stamp(source)?!=stamp {return Err("source archive changed during ingestion".to_owned());}
    let receipt=Receipt{version:VERSION,stamp,bundle:Blob{offset:0_u64,length:u64::try_from(bundle.len()).map_err(|error|error.to_string())?,digest:Digest::bytes(&bundle)},entries:materialized};
    let target=directory.join(BUNDLE);storage.write_atomic(&target,&bundle)?;
    if storage.length(&target)?!=Some(receipt.bundle.length)||(verify&&!storage.verify(&target,&receipt.bundle)?) {return Err("materialized archive bundle failed integrity verification".to_owned());}
    storage.write_atomic(&directory.join(RECEIPT),&serde_json::to_vec(&receipt).map_err(|error|error.to_string())?)?;
    Ok(Prepared {receipt,directory,reused:false})
}
/// Bounded append returns exact source-independent range metadata and corruption checks.
fn append(bundle:&mut Vec<u8>,bytes:&[u8])->Result<Blob,String> {
    let length=bundle.len().checked_add(bytes.len()).filter(|length|*length<=MAX_BUNDLE).ok_or("unbounded archive materialization")?;
    bundle.try_reserve(bytes.len()).map_err(|error|error.to_string())?;let blob=Blob{offset:u64::try_from(bundle.len()).map_err(|error|error.to_string())?,length:u64::try_from(bytes.len()).map_err(|error|error.to_string())?,digest:Digest::bytes(bytes)};bundle.extend_from_slice(bytes);
    if bundle.len()!=length {return Err("archive append length mismatch".to_owned());}Ok(blob)
}
