//! Checked source decoding with exact original raw RIM samples and short-read handling.
use std::io::{Read,Seek,SeekFrom};
use unciv::{ZfsFile,ZfsEntry};
/// Maximum entry count prevents malformed header-driven allocations/loops.
const MAX_ENTRIES:u32=100_000_u32;
/// Bound one decoded source image independently of malformed dimensions.
const MAX_IMAGE_BYTES:usize=256_usize*1024_usize*1024_usize;
/// Original native samples; caller-specific chroma/555-565 expansion happens later.
pub(super) struct Raster {
    /// Native source width.
    pub(super) width:u32,
    /// Native source height.
    pub(super) height:u32,
    /// Original565 marker, not inferred from a filename.
    pub(super) six_bit_green:bool,
    /// Exactly unciv's shifted RGBA samples, including opaque alpha.
    pub(super) data:Vec<u8>,
}
/// Reads little-endian header words without unchecked untrusted indexing.
#[expect(clippy::little_endian_bytes,reason="Released ZFS/RIM headers explicitly encode little endian on all supported platforms")]
fn word(bytes:&[u8],offset:usize)->Result<u32,String> {
    let raw: [u8;4]=bytes.get(offset..offset.saturating_add(4_usize)).ok_or("truncated32-bit header")?.try_into().map_err(|error:core::array::TryFromSliceError|error.to_string())?;Ok(u32::from_le_bytes(raw))
}
/// Reads one exact little-endian packed channel word.
#[expect(clippy::little_endian_bytes,reason="Released RIM packed sample words are explicitly little endian, never platform endian")]
fn short(bytes:&[u8],offset:usize)->Result<u16,String> {
    let raw:[u8;2]=bytes.get(offset..offset.saturating_add(2_usize)).ok_or("truncated16-bit sample")?.try_into().map_err(|error:core::array::TryFromSliceError|error.to_string())?;Ok(u16::from_le_bytes(raw))
}
/// Validates unsafe header divisors/name sizes before using the original library parser.
pub(super) fn entries(reader:&mut(impl Read+Seek),length:u64)->Result<Vec<ZfsEntry>,String> {
    let mut header=[0_u8;28_usize];reader.read_exact(&mut header).map_err(|error|error.to_string())?;
    if word(&header,0_usize)?!=unciv::ZFS_SIGNATURE {return Err("invalid ZFS signature".to_owned());}
    let name=word(&header,8_usize)?;let per_table=word(&header,12_usize)?;let count=word(&header,16_usize)?;let table=word(&header,24_usize)?;
    if name==0_u32||name>4096_u32||per_table==0_u32||per_table>MAX_ENTRIES||count>MAX_ENTRIES||u64::from(count)>length.checked_div(20_u64).unwrap_or(0_u64)||u64::from(table).saturating_add(4_u64)>length {return Err("invalid/unbounded ZFS table geometry".to_owned());}
    reader.seek(SeekFrom::Start(0_u64)).map_err(|error|error.to_string())?;
    let archive=ZfsFile::from_stream(reader).map_err(|error|error.to_string())?;
    for entry in &archive.files {
        let offset=u64::try_from(entry.offset).map_err(|error|error.to_string())?;let size=u64::try_from(entry.size).map_err(|error|error.to_string())?;
        if offset.checked_add(size).is_none_or(|end|end>length) {return Err(format!("entry exceeds source bounds: {}",entry.name));}
        let normalized=entry.name.replace('\\',"/");
        if normalized.starts_with('/')||normalized.contains(':')||normalized.contains('\0')||normalized.split('/').any(|part|part=="..") {return Err(format!("unsupported archive entry path: {}",entry.name));}
    }
    Ok(archive.files)
}
/// Read EXACTLY advertised bytes: `unciv::ZfsEntry::read_data` uses only one `Read` call.
pub(super) fn raw(reader:&mut(impl Read+Seek),entry:&ZfsEntry)->Result<Vec<u8>,String> {
    reader.seek(SeekFrom::Start(u64::try_from(entry.offset).map_err(|error|error.to_string())?)).map_err(|error|error.to_string())?;
    let mut bytes=Vec::new();bytes.try_reserve_exact(entry.size).map_err(|error|error.to_string())?;bytes.resize(entry.size,0_u8);reader.read_exact(&mut bytes).map_err(|error|error.to_string())?;Ok(bytes)
}
/// Source-equivalent RIM conversion with checked pitch/dimensions instead of u16 underflow.
pub(super) fn image(bytes:&[u8])->Result<Raster,String> {
    if word(bytes,0_usize)?!=unciv::RIM_SIGNATURE {return Err("invalid RIM signature".to_owned());}
    let width=short(bytes,8_usize)?;let height=short(bytes,10_usize)?;let pitch=short(bytes,12_usize)?;let format=short(bytes,14_usize)?;
    let row_bytes=usize::from(width).checked_mul(2_usize).ok_or("RIM row overflow")?;
    if width==0_u16||height==0_u16||usize::from(pitch)<row_bytes||format>1_u16 {return Err("unsupported RIM dimensions/pitch/format".to_owned());}
    let count=usize::from(width).checked_mul(usize::from(height)).and_then(|pixels|pixels.checked_mul(4_usize)).filter(|size|*size<=MAX_IMAGE_BYTES).ok_or("unbounded RIM raster")?;
    let required=usize::from(height).saturating_sub(1_usize).checked_mul(usize::from(pitch)).and_then(|size|size.checked_add(row_bytes)).and_then(|size|size.checked_add(16_usize)).ok_or("RIM payload overflow")?;
    if required>bytes.len() {return Err("truncated RIM pixels".to_owned());}
    let mut data=Vec::new();data.try_reserve_exact(count).map_err(|error|error.to_string())?;
    for y in 0_usize..usize::from(height) {for x in 0_usize..usize::from(width) {
        let offset=16_usize.saturating_add(y.saturating_mul(usize::from(pitch))).saturating_add(x.saturating_mul(2_usize));let pixel=short(bytes,offset)?;
        let red=if format==1_u16 {(pixel>>11_u16)&31_u16}else{(pixel>>10_u16)&31_u16};let green=if format==1_u16 {((pixel>>5_u16)&63_u16)<<2_u16}else{((pixel>>5_u16)&31_u16)<<3_u16};let blue=(pixel&31_u16)<<3_u16;
        data.extend_from_slice(&[u8::try_from(red<<3_u16).map_err(|error|error.to_string())?,u8::try_from(green).map_err(|error|error.to_string())?,u8::try_from(blue).map_err(|error|error.to_string())?,255_u8]);
    }}
    Ok(Raster {width:u32::from(width),height:u32::from(height),six_bit_green:format==1_u16,data})
}
