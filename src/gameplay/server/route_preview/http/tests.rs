//! Pure byte transports: no sockets, worker threads, files, services or timing sleeps.
use super::{exchange,no_store,request};
use alloc::sync::Arc;
use core::{sync::atomic::{AtomicBool,Ordering},time::Duration};
use std::io::{self,Read,Write,ErrorKind};

/// Distinct read/write buffers with explicit partial/timeout/cancel controls.
struct Fake {
    /// Synthetic response bytes.
    response:io::Cursor<Vec<u8>>,
    /// Actual request bytes observed at the protocol boundary.
    written:Vec<u8>,
    /// Optional cancellation triggered from an injected read callback.
    cancel:Option<Arc<AtomicBool>>,
    /// First read simulates an ordinary bounded socket timeout.
    timeout:bool,
}
impl Read for Fake {
    fn read(&mut self,buf:&mut[u8])->io::Result<usize> {if self.timeout {self.timeout=false;if let Some(cancel)=self.cancel.as_ref() {cancel.store(true,Ordering::Relaxed);}return Err(io::Error::from(ErrorKind::TimedOut));}let length=buf.len().min(3_usize);self.response.read(&mut buf[..length])}
}
impl Write for Fake {
    fn write(&mut self,buf:&[u8])->io::Result<usize> {let length=buf.len().min(7_usize);self.written.extend_from_slice(&buf[..length]);Ok(length)}
    fn flush(&mut self)->io::Result<()> {Ok(())}
}
#[test]
fn readonly_route_exchange_preserves_exact_post_headers_body_and_partial_io() {
    let body="{\"session_id\":71}";let wire=request("/prefix/game/44/route-preview","example:9000",body);assert_eq!(wire,format!("POST /prefix/game/44/route-preview HTTP/1.1\r\nHost: example:9000\r\nConnection: close\r\nAccept: application/json\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",body.len()),"single fixed read with no execution/idempotency/actor/source headers");let response=b"HTTP/1.1 200 OK\r\nCache-Control: no-store\r\n\r\n{}".to_vec();let mut io=Fake {response:io::Cursor::new(response.clone()),written:Vec::new(),cancel:None,timeout:true};let actual=exchange(&mut io,wire.as_bytes(),&AtomicBool::new(false),Duration::from_secs(5_u64),||Duration::ZERO).expect("partial byte read");assert_eq!(actual,response,"no stripped/truncated body");assert_eq!(io.written,wire.as_bytes(),"timeouts never duplicate the POST or a command body");assert!(no_store(&actual),"actual successful read contract");
}
#[test]
fn readonly_route_exchange_obeys_precancel_inflight_cancel_and_deadline_without_retries() {
    let cancel=Arc::new(AtomicBool::new(true));let mut io=Fake {response:io::Cursor::new(Vec::new()),written:Vec::new(),cancel:None,timeout:false};assert!(exchange(&mut io,b"read",&cancel,Duration::from_secs(5_u64),||Duration::ZERO).is_err(),"cancel before IO");assert!(io.written.is_empty(),"precancel sends nothing");
    cancel.store(false,Ordering::Relaxed);io.cancel=Some(Arc::clone(&cancel));io.timeout=true;assert!(exchange(&mut io,b"read",&cancel,Duration::from_secs(5_u64),||Duration::ZERO).is_err(),"timeout callback cancellation stops the next read, not a command resync");assert_eq!(io.written,b"read","no read-query retry");
    cancel.store(false,Ordering::Relaxed);io.written.clear();assert!(exchange(&mut io,b"read",&cancel,Duration::from_secs(5_u64),||Duration::from_secs(5_u64)).is_err(),"absolute deadline even before write");assert!(io.written.is_empty(),"deadline cannot send old query");
    for malformed in [b"HTTP/1.1 200 OK\r\n\r\n{}".as_slice(),b"HTTP/1.1 200 OK\r\nCache-Control: private\r\n\r\n{}",b"not an HTTP header"] {assert!(!no_store(malformed),"missing no-store is not a certified read response");}
}
