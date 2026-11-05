//! Bounded session-local immutable asset results, including negative lookups.
use alloc::{rc::Rc,string::String,vec::Vec};

/// Maximum distinct installed artwork requests retained by one source/cache owner.
const MAX_ENTRIES:usize=256_usize;
/// Upper bound on retained image payloads; oversized images still load normally.
const MAX_BYTES:usize=64_usize*1024_usize*1024_usize;

/// One immutable result; errors count toward entry capacity, not raster payload.
struct Entry<T,E> {
    /// Exact normalized source identity, not game revision or a guessed basename.
    key:String,
    /// Shared image/texture, or original typed failure for stable fallback semantics.
    result:Result<Rc<T>,E>,
    /// Accounted decoded/uploaded raster payload.
    bytes:usize,
}

/// Bounded LRU; the surrounding session owns source/renderer identity and invalidation.
pub struct Memo<T,E> {
    /// Oldest result first; warm requests move the same allocation to the back.
    entries:Vec<Entry<T,E>>,
    /// Current retained payload bytes.
    bytes:usize,
}
impl<T,E> Default for Memo<T,E> {
    fn default()->Self {Self {entries:Vec::new(),bytes:0_usize}}
}
impl<T,E:Clone> Memo<T,E> {
    /// Invokes decode/upload only on a cold key, preserving exact errors and ownership.
    pub fn get(&mut self,key:String,load:impl FnOnce()->Result<T,E>,weight:impl FnOnce(&T)->usize)->Result<Rc<T>,E> {
        if let Some(index)=self.entries.iter().position(|entry|entry.key==key) {
            let entry=self.entries.remove(index);let result=entry.result.clone();self.entries.push(entry);return result;
        }
        let result=load().map(Rc::new);
        let bytes=result.as_ref().map_or(0_usize,|asset|weight(asset));
        if bytes<=MAX_BYTES {
            while !self.entries.is_empty() && (self.entries.len()>=MAX_ENTRIES || self.bytes.saturating_add(bytes)>MAX_BYTES) {
                let old=self.entries.remove(0_usize);self.bytes=self.bytes.saturating_sub(old.bytes);
            }
            self.bytes=self.bytes.saturating_add(bytes);
            self.entries.push(Entry {key,result:result.clone(),bytes});
        }
        result
    }
}

#[cfg(test)]
mod tests;
