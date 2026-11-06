//! Versioned archive identity and immutable raw/native-RGBA bundle receipts.
use serde::{Serialize,Deserialize};
/// Increment only when packed pixel interpretation or receipt semantics change.
pub(super) const VERSION:u32=2_u32;
/// Canonical source identity retains nanoseconds and non-UTF8 native path bytes.
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
pub(super) struct Stamp {
    /// Canonical platform-encoded path, never deserialized into a write destination.
    pub(super) source:Vec<u8>,
    /// Original archive byte length.
    pub(super) length:u64,
    /// Absolute duration seconds from the Unix epoch.
    pub(super) seconds:u64,
    /// Full subsecond identity, not the previous coarse seconds-only signature.
    pub(super) nanos:u32,
    /// Distinguishes equally distant pre/post-epoch modification times.
    pub(super) before_epoch:bool,
}
/// Checked immutable byte range in the application-owned bundle.
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
pub(super) struct Blob {
    /// Inclusive starting byte, never an archive-provided output filename.
    pub(super) offset:u64,
    /// Exact stored payload length.
    pub(super) length:u64,
    /// Stable accidental-corruption check, not an authentication/permission token.
    pub(super) digest:u64,
}
/// Native-resolution canonical RIM samples BEFORE consumer-specific chroma/bit expansion.
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
pub(super) struct Image {
    /// Source native width, never a downsampled variant.
    pub(super) width:u32,
    /// Source native height.
    pub(super) height:u32,
    /// True only for original RGB565; menus retain shifts, gameplay expands low bits.
    pub(super) six_bit_green:bool,
    /// Row-major RGBA, alpha255 before the original consumer's chroma rule.
    pub(super) pixels:Blob,
}
/// One original entry, with immutable raw bytes and optional preconverted pixels.
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
pub(super) struct Entry {
    /// Original lookup name; never used to construct output paths.
    pub(super) name:String,
    /// Original uninterpreted bytes (WAV and other binary assets included).
    pub(super) raw:Blob,
    /// Preconverted RIM pixels; source555/565 namespaces remain independent.
    pub(super) image:Option<Image>,
    /// Unsupported/corrupt optional RIMs fail consistently without repeated decoding.
    pub(super) image_error:Option<String>,
}
/// Published LAST, only after the complete bundle is atomically durable/validated.
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
pub(super) struct Receipt {
    /// Materialization/pixel protocol version.
    pub(super) version:u32,
    /// Exact source metadata sampled before and after ingestion.
    pub(super) stamp:Stamp,
    /// Whole bundle integrity and expected length.
    pub(super) bundle:Blob,
    /// Original archive order, preserving first case-insensitive match semantics.
    pub(super) entries:Vec<Entry>,
}
/// Stable streaming FNV-1a; cache identity/integrity only, NEVER server/security authority.
pub(super) struct Digest(u64);
impl Default for Digest {fn default()->Self {Self(0xcbf2_9ce4_8422_2325_u64)}}
impl Digest {
    /// Exactly the same digest regardless of I/O read chunk boundaries.
    pub(super) fn update(&mut self,bytes:&[u8]) {for byte in bytes {self.0^=u64::from(*byte);self.0=self.0.wrapping_mul(0x0000_0100_0000_01b3_u64);}}
    /// Current streaming checksum.
    pub(super) const fn value(&self)->u64 {self.0}
    /// Hashes one complete immutable payload.
    pub(super) fn bytes(bytes:&[u8])->u64 {let mut digest=Self::default();digest.update(bytes);digest.value()}
}
