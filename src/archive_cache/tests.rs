//! Accurate archive bytes and a wholly in-memory filesystem/lock boundary.
#![expect(clippy::little_endian_bytes,reason="Authored ZFS/RIM binary fixtures must encode original little-endian headers, not native endian")]
#![expect(clippy::pattern_type_mismatch,reason="Borrow original authored entry tuples without cloning their owned source payloads")]
use super::{engine,store::Store,model::{Stamp,Blob,Digest}};
use alloc::{collections::BTreeMap,rc::Rc};
use core::cell::RefCell;
use std::{io::{Cursor,Read,Seek,SeekFrom},path::{Path,PathBuf}};
/// Real Read/Seek contract that intentionally never satisfies a large single read.
struct ShortSource(Cursor<Vec<u8>>);
impl Read for ShortSource {fn read(&mut self,buf:&mut[u8])->std::io::Result<usize> {let length=buf.len().min(3_usize);self.0.read(&mut buf[..length])}}
impl Seek for ShortSource {fn seek(&mut self,pos:SeekFrom)->std::io::Result<u64> {self.0.seek(pos)}}
/// Persisted files/stat records and observable operations; no OS files/threads.
#[derive(Default,Clone)]
struct Memory {
    /// Independent same-process/restarted engines share only explicit persisted data.
    state:Rc<RefCell<MemoryState>>,
}
/// Fake storage contract, including atomic replace failure before publication.
#[derive(Default,Clone)]
struct MemoryState {
    /// Source and private materialized file bytes.
    files:BTreeMap<PathBuf,Vec<u8>>,
    /// Explicit immutable source signatures, independent from output files.
    stamps:BTreeMap<PathBuf,Stamp>,
    /// Count real original-archive opens, never bundle reads.
    opens:Vec<PathBuf>,
    /// Completed atomic replacements in operation order.
    writes:Vec<PathBuf>,
    /// Inject a transaction fault at an exact target filename.
    fail_write:Option<String>,
    /// Simulate success-returning incomplete output; publication must still fail.
    truncate_write:Option<String>,
    /// Simulate concurrent source replacement between initial stat and source read.
    mutate_on_open:Option<PathBuf>,
}
impl Memory {
    /// Installs authored bytes into memory with nanosecond-resolution identity.
    fn source(&self,path:&Path,bytes:Vec<u8>,nanos:u32) {
        let length=u64::try_from(bytes.len()).expect("small authored source");let mut state=self.state.borrow_mut();state.files.insert(path.to_path_buf(),bytes);state.stamps.insert(path.to_path_buf(),Stamp {source:path.as_os_str().as_encoded_bytes().to_vec(),length,seconds:42_u64,nanos,before_epoch:false});
    }
}
impl Store for Memory {
    type Source=ShortSource;
    type Lease=();
    fn stamp(&self,path:&Path)->Result<Stamp,String> {self.state.borrow().stamps.get(path).cloned().ok_or_else(||format!("missing source {}",path.display()))}
    fn open(&self,path:&Path)->Result<Self::Source,String> {let mut state=self.state.borrow_mut();state.opens.push(path.to_path_buf());if state.mutate_on_open.as_deref()==Some(path) {if let Some(stamp)=state.stamps.get_mut(path) {stamp.nanos=stamp.nanos.saturating_add(1_u32);}}state.files.get(path).cloned().map(|bytes|ShortSource(Cursor::new(bytes))).ok_or_else(||"source open fault".to_owned())}
    fn read(&self,path:&Path)->Result<Option<Vec<u8>>,String> {Ok(self.state.borrow().files.get(path).cloned())}
    fn range(&self,path:&Path,blob:&Blob)->Result<Vec<u8>,String> {let state=self.state.borrow();let bytes=state.files.get(path).ok_or("missing bundle")?;let start=usize::try_from(blob.offset).map_err(|error|error.to_string())?;let size=usize::try_from(blob.length).map_err(|error|error.to_string())?;bytes.get(start..start.saturating_add(size)).map(<[u8]>::to_vec).ok_or_else(||"short range".to_owned())}
    fn length(&self,path:&Path)->Result<Option<u64>,String> {self.state.borrow().files.get(path).map(|bytes|u64::try_from(bytes.len()).map_err(|error|error.to_string())).transpose()}
    fn write_atomic(&self,path:&Path,bytes:&[u8])->Result<(),String> {let mut state=self.state.borrow_mut();if path.file_name().and_then(|name|name.to_str())==state.fail_write.as_deref() {return Err("injected atomic publication fault".to_owned());}let payload=if path.file_name().and_then(|name|name.to_str())==state.truncate_write.as_deref() {bytes.get(..bytes.len().saturating_sub(1_usize)).unwrap_or(&[]).to_vec()}else{bytes.to_vec()};state.files.insert(path.to_path_buf(),payload);state.writes.push(path.to_path_buf());Ok(())}
    fn lock(&self,_path:&Path)->Result<Self::Lease,String> {Ok(())}
}
/// Authored native1x1 RIM sample, with original555/565 selector.
fn rim(pixel:u16,six_bit_green:bool)->Vec<u8> {
    let mut bytes=Vec::new();bytes.extend_from_slice(&unciv::RIM_SIGNATURE.to_le_bytes());bytes.extend_from_slice(&0_u32.to_le_bytes());for word in [1_u16,1_u16,2_u16,u16::from(six_bit_green),pixel] {bytes.extend_from_slice(&word.to_le_bytes());}bytes
}
/// Accurate single-table original ZFS header/entry offsets; original library parses it.
fn zfs(entries:&[(&str,Vec<u8>)])->Vec<u8> {
    let mut bytes=Vec::new();let count=u32::try_from(entries.len()).expect("authored entry count");
    for word in [unciv::ZFS_SIGNATURE,1_u32,32_u32,count.max(1_u32),count,0_u32,64_u32] {bytes.extend_from_slice(&word.to_le_bytes());}bytes.resize(64_usize,0_u8);bytes.extend_from_slice(&0_u32.to_le_bytes());
    let mut offset=68_u32.saturating_add(count.saturating_mul(52_u32));
    for (name,data) in entries {let mut field=[0_u8;32_usize];field.get_mut(..name.len()).expect("authored name").copy_from_slice(name.as_bytes());bytes.extend_from_slice(&field);let length=u32::try_from(data.len()).expect("authored payload");for word in [offset,0_u32,length,0_u32,0_u32] {bytes.extend_from_slice(&word.to_le_bytes());}offset=offset.saturating_add(length);}
    for (_name,data) in entries {bytes.extend_from_slice(data);}bytes
}
#[test]
fn completed_archive_is_not_reingested_after_restart_or_a_sibling_changes() {
    let storage=Memory::default();let one=Path::new("/install/pic555.zfs");let two=Path::new("/install/pic565.zfs");let destination=Path::new("/private-cache");
    storage.source(one,zfs(&[("same.rim",rim(0x7c1f_u16,false))]),1_u32);storage.source(two,zfs(&[("same.rim",rim(0xf81f_u16,true))]),1_u32);
    let first=engine::prepare(&storage,one,destination).expect("first555");let second=engine::prepare(&storage,two,destination).expect("first565");assert!(!first.reused&&!second.reused,"first ingest performs actual source conversion");
    let restarted=Memory {state:Rc::new(RefCell::new(storage.state.borrow().clone()))};
    assert!(engine::prepare(&restarted,one,destination).expect("restart555").reused,"unchanged completed archive must survive process metadata loss");
    assert!(engine::prepare(&restarted,two,destination).expect("restart565").reused,"separate555/565 receipts remain independent");
    restarted.source(two,zfs(&[("same.rim",rim(0x07e0_u16,true))]),2_u32);
    assert!(engine::prepare(&restarted,one,destination).expect("unchanged sibling").reused,"a changed565 archive cannot redo555");assert!(!engine::prepare(&restarted,two,destination).expect("changed archive").reused,"same-size/same-second nanosecond change must reingest only the affected archive");
    assert_eq!(restarted.state.borrow().opens,vec![one.to_path_buf(),two.to_path_buf(),two.to_path_buf()],"original ZFS opens only once per completed unchanged archive");
    assert_ne!(first.receipt.stamp,second.receipt.stamp,"same RIM name never aliases source archive namespaces");
    assert_ne!(Digest::bytes(&rim(0x7c1f_u16,false)),Digest::bytes(&rim(0xf81f_u16,true)),"authored source format bytes differ");
}
#[test]
fn canonical_bundle_preserves_original_raw_samples_formats_and_short_reads() {
    let storage=Memory::default();let source=Path::new("/install/art.zfs");let raw=vec![1_u8,2_u8,3_u8,4_u8,5_u8,6_u8,7_u8];
    let original=zfs(&[("555.rim",rim(0x7c1f_u16,false)),("565.rim",rim(0x07e0_u16,true)),("sound.wav",raw.clone())]);storage.source(source,original.clone(),1_u32);
    let prepared=engine::prepare(&storage,source,Path::new("/cache")).expect("source materializes");let bundle=prepared.directory.join(engine::BUNDLE);
    for (entry,expected,green) in [(&prepared.receipt.entries[0_usize],vec![248_u8,0_u8,248_u8,255_u8],false),(&prepared.receipt.entries[1_usize],vec![0_u8,252_u8,0_u8,255_u8],true)] {
        let image=entry.image.as_ref().expect("canonical RIM pixels");assert_eq!(storage.range(&bundle,&image.pixels).expect("cached range"),expected,"menu retains raw shifted samples; gameplay expands/chroma only after loading");assert_eq!((image.width,image.height,image.six_bit_green),(1_u32,1_u32,green),"native dimensions/format are exact");
    }
    assert_eq!(storage.range(&bundle,&prepared.receipt.entries[2_usize].raw).expect("cached WAV"),raw,"short reads must not silently zero-fill original raw bytes");
    for format in [0_u16,1_u16] {let mut padded=Vec::new();for word in [unciv::RIM_SIGNATURE,0_u32] {padded.extend_from_slice(&word.to_le_bytes());}for word in [3_u16,2_u16,8_u16,format] {padded.extend_from_slice(&word.to_le_bytes());}for row in [[0xffff_u16,0x07e0_u16,0x7c1f_u16],[0x0000_u16,0xf800_u16,0x001f_u16]] {for pixel in row {padded.extend_from_slice(&pixel.to_le_bytes());}padded.extend_from_slice(&[17_u8,23_u8]);}let decoded=super::codec::image(&padded).expect("checked padded RIM");let reference=unciv::RimImage::from_stream(&mut Cursor::new(padded)).expect("independent original padded RIM");assert_eq!(decoded.data,reference.to_rgba_bytes(),"both native formats preserve every odd-width padded-row sample");}
    assert_eq!(storage.state.borrow().files.get(source),Some(&original),"preparation never writes/changes original archives");
    let mut reference_stream=Cursor::new(rim(0x07e0_u16,true));let reference=unciv::RimImage::from_stream(&mut reference_stream).expect("independent decoder");assert_eq!(storage.range(&bundle,&prepared.receipt.entries[1_usize].image.as_ref().expect("image").pixels).expect("pixels"),reference.to_rgba_bytes(),"exact old decoder, not an approximate conversion");
}
#[test]
fn failed_later_archive_or_receipt_does_not_reingest_completed_siblings() {
    let storage=Memory::default();let one=Path::new("/install/a.zfs");let two=Path::new("/install/b.zfs");let root=Path::new("/cache");storage.source(one,zfs(&[("a.rim",rim(0xffff_u16,true))]),1_u32);storage.source(two,zfs(&[("b.rim",rim(0_u16,false))]),1_u32);
    engine::prepare(&storage,one,root).expect("first completed");storage.state.borrow_mut().fail_write=Some(engine::RECEIPT.to_owned());assert!(engine::prepare(&storage,two,root).is_err(),"atomic receipt failure never reports completion");storage.state.borrow_mut().fail_write=None;
    assert!(engine::prepare(&storage,one,root).expect("earlier success").reused,"completed sibling survives partial installation failure");assert!(!engine::prepare(&storage,two,root).expect("retry incomplete").reused,"only unpublished work may repeat");
    assert_eq!(storage.state.borrow().opens,vec![one.to_path_buf(),two.to_path_buf(),two.to_path_buf()],"no whole-installation retry");
}
#[test]
fn missing_corrupt_or_malformed_private_output_repairs_only_its_own_archive() {
    let storage=Memory::default();let source=Path::new("/install/art.zfs");let root=Path::new("/cache");storage.source(source,zfs(&[("a.rim",rim(0xffff_u16,true))]),1_u32);let prepared=engine::prepare(&storage,source,root).expect("initial");let bundle=prepared.directory.join(engine::BUNDLE);let receipt=prepared.directory.join(engine::RECEIPT);
    if let Some(bytes)=storage.state.borrow_mut().files.get_mut(&bundle) {bytes[0_usize]^=1_u8;}
    assert!(!engine::prepare(&storage,source,root).expect("same-size corrupt output repair").reused,"length alone is not integrity");storage.state.borrow_mut().files.remove(&bundle);assert!(!engine::prepare(&storage,source,root).expect("missing bundle repair").reused,"receipt alone never proves completion");storage.state.borrow_mut().files.insert(receipt,b"invalid json".to_vec());assert!(!engine::prepare(&storage,source,root).expect("malformed receipt repair").reused,"corrupt private metadata is recoverable");
}
#[test]
fn abort_short_output_and_changing_source_cannot_publish_complete_receipts() {
    for fault in 0_u8..3_u8 {
        let storage=Memory::default();let source=Path::new("/install/art.zfs");let root=Path::new("/cache");storage.source(source,zfs(&[("a.rim",rim(0xffff_u16,true))]),1_u32);let stamp=storage.stamp(source).expect("signature");let directory=engine::directory(root,&stamp);
        if fault==1_u8 {storage.state.borrow_mut().truncate_write=Some(engine::BUNDLE.to_owned());}
        if fault==2_u8 {storage.state.borrow_mut().mutate_on_open=Some(source.to_path_buf());}
        let result=engine::prepare_progress(&storage,source,root,true,|progress|{if fault==0_u8&&matches!(progress,super::Progress::Entry {..}) {return Err("explicit user stop".to_owned());}Ok(())});assert!(result.is_err(),"fault{fault} must not acknowledge incomplete ingestion");assert!(!storage.state.borrow().files.contains_key(&directory.join(engine::RECEIPT)),"receipt is the last validated atomic write");
    }
}
#[test]
fn session_reads_share_native_pixels_raw_names_failures_and_repair_without_zfs_reopens() {
    let storage=Memory::default();let source=Path::new("/read-api/art.zfs");let root=Path::new("/read-api/private");storage.source(source,zfs(&[("Same.RIM",rim(0x07e0_u16,true)),("Sound.WAV",vec![17_u8,18_u8,19_u8]),("Unused.RIM",b"unsupported".to_vec())]),1_u32);
    let (_first_entry,mut pixels)=super::read_using(&storage,source,root,"same.rim",true).expect("first menu/game image");assert_eq!(pixels,vec![0_u8,252_u8,0_u8,255_u8],"consumer gets canonical source samples");pixels[0_usize]=99_u8;
    let (_same_entry,again)=super::read_using(&storage,source,root,"SAME.RIM",true).expect("next session image");assert_eq!(again,vec![0_u8,252_u8,0_u8,255_u8],"bevel/chroma changes cannot mutate persistent canonical pixels");
    let (entry,wav)=super::read_using(&storage,source,root,"sound.wav",false).expect("same archive raw audio");assert_eq!(entry.name,"Sound.WAV","original case-insensitive first-match name preserved");assert_eq!(wav,vec![17_u8,18_u8,19_u8],"audio does not reparse ZFS or modify bytes");
    for _attempt in 0_u8..3_u8 {assert!(super::read_using(&storage,source,root,"missing.rim",true).is_err(),"missing optional entry stays missing");assert!(super::read_using(&storage,source,root,"unused.rim",true).is_err(),"unsupported optional entry fails consistently");}
    assert_eq!(storage.state.borrow().opens.len(),1_usize,"all menu/gameplay/audio sessions share original ingestion");
    let (prepared,_reused)=super::shared_using(&storage,source,root,true,|_|Ok(())).expect("current metadata");let image=prepared.receipt.entries[0_usize].image.as_ref().expect("image descriptor");let offset=usize::try_from(image.pixels.offset).expect("test offset");storage.state.borrow_mut().files.get_mut(&prepared.directory.join(engine::BUNDLE)).expect("bundle")[offset]^=1_u8;
    let (_repaired_entry,repaired)=super::read_using(&storage,source,root,"same.rim",true).expect("one precise corrupt-bundle repair");assert_eq!(repaired,again,"corrupt pixels never escape a warm metadata hit");assert_eq!(storage.state.borrow().opens.len(),2_usize,"only actual private corruption permits another ingest");
    storage.state.borrow_mut().stamps.remove(source);assert!(super::read_using(&storage,source,root,"same.rim",true).is_err(),"missing source cannot be silently replaced with foreign cached data");
}
#[test]
fn full_verification_upgrades_a_previous_length_only_session() {
    let storage=Memory::default();let source=Path::new("/verify-upgrade/art.zfs");let root=Path::new("/verify-upgrade/private");storage.source(source,zfs(&[("same.rim",rim(0xffff_u16,true))]),1_u32);
    let (prepared,_reused)=super::shared_using(&storage,source,root,false,|_|Ok(())).expect("explicit length-only preparation");storage.state.borrow_mut().files.get_mut(&prepared.directory.join(engine::BUNDLE)).expect("bundle")[0_usize]^=1_u8;
    let (_prepared,reused)=super::shared_using(&storage,source,root,true,|_|Ok(())).expect("full verification upgrade");assert!(!reused,"unverified memo cannot skip requested full integrity");assert_eq!(storage.state.borrow().opens.len(),2_usize,"only corrupted output reingested");
}
#[test]
fn malformed_sources_are_bounded_and_unsupported_optional_rims_are_not_redecoded() {
    for bytes in [zfs(&[("../escape.rim",rim(0_u16,true))]),{let mut bytes=zfs(&[("a.rim",rim(0_u16,true))]);bytes[12_usize..16_usize].copy_from_slice(&0_u32.to_le_bytes());bytes},{let mut bytes=zfs(&[("a.rim",rim(0_u16,true))]);bytes.truncate(100_usize);bytes}] {
        let storage=Memory::default();let source=Path::new("/install/bad.zfs");storage.source(source,bytes,1_u32);assert!(engine::prepare(&storage,source,Path::new("/cache")).is_err(),"bad path/divisor/truncated table has no side effects outside private storage");assert!(storage.state.borrow().writes.is_empty(),"invalid source publishes no data or receipt");
    }
    for offset in [8_usize,12_usize,14_usize] {let mut malformed=rim(0xffff_u16,true);malformed[offset..offset.saturating_add(2_usize)].copy_from_slice(&if offset==14_usize {2_u16}else{0_u16}.to_le_bytes());assert!(super::codec::image(&malformed).is_err(),"zero width/undersized pitch/unsupported format is a checked decode error");}
    let mut truncated=rim(0xffff_u16,true);truncated.pop();assert!(super::codec::image(&truncated).is_err(),"short native pixel payload cannot become zero-filled pixels");
    let storage=Memory::default();let source=Path::new("/install/optional.zfs");storage.source(source,zfs(&[("unused.rim",b"unsupported".to_vec())]),1_u32);let first=engine::prepare(&storage,source,Path::new("/cache")).expect("unsupported optional entry retained raw");assert!(first.receipt.entries[0_usize].image_error.is_some(),"failed decode result is persistent, not an invented replacement");assert!(engine::prepare(&storage,source,Path::new("/cache")).expect("same source cached").reused,"unused corrupt entry cannot trigger endless archive ingestion");assert_eq!(storage.state.borrow().opens.len(),1_usize,"one attempt per completed unchanged archive");
}
