//! One bounded cancellable POST read, with no command gateway/retries/receipts.
use super::{Forecast,Response,Scope};
use crate::gameplay::{GameplayError,runtime_error,server::{HTTP_TIMEOUT,ServerClient,parse_http_response}};
use core::{sync::atomic::{AtomicBool,Ordering},time::Duration};
use std::{io::{Read,Write,ErrorKind},net::{TcpStream,ToSocketAddrs},time::Instant};

/// Cancellation granularity for blocking socket work, independent of the SDL thread.
const POLL:Duration=Duration::from_millis(50_u64);
/// Actual server JSON response bound plus bounded HTTP/chunk framing overhead.
const MAX_WIRE_BYTES:usize=0x0404_0000_usize;
/// Actual server JSON body limit.
const MAX_BODY_BYTES:usize=0x0400_0000_usize;

/// Fetch/validate one scoped observation; separate free transport from the pure scope API.
pub(super) fn read(scope:&Scope,client:&ServerClient,cancel:&AtomicBool)->Result<Forecast,GameplayError> {
        /* Current http/route_preview.go::serveRoutePreview and service/
         * route_preview.go::PreviewRoute are no-store authenticated reads.
         * Keep this transport separate from PreparedCommand/post_json and its
         * retry/ID/recovery policies. Socket polls bound cancellation latency;
         * the one worker owns IO and validation, never SDL/canonical state.
         */
        let started=Instant::now();check(cancel,started.elapsed(),HTTP_TIMEOUT)?;
        let address=client.endpoint.socket_address();let resolved=address.to_socket_addrs().map_err(|error|runtime_error(format!("route preview DNS: {error}")))?.next().ok_or_else(||runtime_error("route preview address unavailable".to_owned()))?;
        let mut stream=loop {
            check(cancel,started.elapsed(),HTTP_TIMEOUT)?;
            match TcpStream::connect_timeout(&resolved,POLL) {Ok(stream)=>break stream,Err(error) if matches!(error.kind(),ErrorKind::TimedOut|ErrorKind::WouldBlock|ErrorKind::Interrupted)=>{},Err(error)=>return Err(runtime_error(format!("route preview connect: {error}")))}
        };
        stream.set_read_timeout(Some(POLL)).map_err(|error|runtime_error(error.to_string()))?;stream.set_write_timeout(Some(POLL)).map_err(|error|runtime_error(error.to_string()))?;
        let request=request(&client.endpoint.path_with_prefix(&scope.path()),&client.endpoint.host_header(),&scope.query().encoded()?);
        let bytes=exchange(&mut stream,request.as_bytes(),cancel,HTTP_TIMEOUT,||started.elapsed())?;
        let response=parse_http_response(&bytes)?;
        if response.status!=200_u16 {return Err(GameplayError::Rejected {rejection:crate::gameplay::server::rejection::Rejection::decode(response.status,&response.body)});}
        if response.body.len()>MAX_BODY_BYTES||response.telemetry.read_mode.as_deref()!=Some("route-preview-v1")||!no_store(&bytes) {return Err(runtime_error("route preview read metadata/body unavailable".to_owned()));}
        check(cancel,started.elapsed(),HTTP_TIMEOUT)?;
        let result:Response=serde_json::from_str(&response.body).map_err(|error|runtime_error(format!("route preview JSON: {error}")))?;result.validate(scope.clone(),cancel)
}
/// Exact request: body session authentication, never actor/controller or command identifiers.
fn request(path:&str,host:&str,body:&str)->String {format!("POST {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\nAccept: application/json\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",body.len())}
/// Shared cooperative deadline/cancel gate; no sleeps/retries on the UI thread.
fn check(cancel:&AtomicBool,elapsed:Duration,timeout:Duration)->Result<(),GameplayError> {
    if cancel.load(Ordering::Relaxed) {return Err(runtime_error("route preview cancelled".to_owned()));}
    if elapsed>=timeout {return Err(runtime_error("route preview deadline exceeded".to_owned()));}Ok(())
}
/// Pure injectable byte exchange, including partial writes, timeout/cancel and wire bounds.
fn exchange(io:&mut(impl Read+Write),request:&[u8],cancel:&AtomicBool,timeout:Duration,mut elapsed:impl FnMut()->Duration)->Result<Vec<u8>,GameplayError> {
    let mut written=0_usize;
    while written<request.len() {
        check(cancel,elapsed(),timeout)?;
        match io.write(&request[written..]) {Ok(0_usize)=>return Err(runtime_error("route preview write closed".to_owned())),Ok(count)=>written=written.saturating_add(count),Err(error) if matches!(error.kind(),ErrorKind::TimedOut|ErrorKind::WouldBlock|ErrorKind::Interrupted)=>{},Err(error)=>return Err(runtime_error(format!("route preview write: {error}")))}
    }
    let mut bytes=Vec::new();let mut buffer=[0_u8;0x4000_usize];
    loop {
        check(cancel,elapsed(),timeout)?;
        match io.read(&mut buffer) {
            Ok(0_usize)=>break,
            Ok(count)=>{if bytes.len().checked_add(count).is_none_or(|length|length>MAX_WIRE_BYTES) {return Err(runtime_error("route preview response exceeds bound".to_owned()));}bytes.extend_from_slice(&buffer[..count]);},
            Err(error) if matches!(error.kind(),ErrorKind::TimedOut|ErrorKind::WouldBlock|ErrorKind::Interrupted)=>{},
            Err(error)=>return Err(runtime_error(format!("route preview read: {error}"))),
        }
    }
    check(cancel,elapsed(),timeout)?;Ok(bytes)
}
/// Successful observations must retain the actual no-store response contract.
fn no_store(bytes:&[u8])->bool {
    let Some(end)=bytes.windows(4_usize).position(|window|window==b"\r\n\r\n") else {return false;};let Ok(header)=core::str::from_utf8(&bytes[..end]) else {return false;};
    header.lines().filter_map(|line|line.split_once(':')).any(|(name,value)|name.eq_ignore_ascii_case("cache-control")&&value.split(',').any(|part|part.trim().eq_ignore_ascii_case("no-store")))
}

/// No sockets/workers/files: only inert partial/timeout/cancel byte streams.
#[cfg(test)]
mod tests;
