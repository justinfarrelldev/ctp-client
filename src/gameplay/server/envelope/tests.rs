//! No live server/files: public combat context and isolated rejection receipt.
use super::PreparedCommand;
use crate::gameplay::{GameplayError,server::{ServerClient,ServerConfig}};
use serde_json::json;
use std::{io::{BufRead,BufReader,Read,Write},net::TcpListener,thread,time::{Duration,Instant}};

#[test]
fn cell_combat_diagnostics_contain_only_valid_game_and_revision_not_private_payload() {
    let mut command=PreparedCommand {path:"/game/143/combat".to_owned(),body:json!({"expected_revision":426_i64,"session_id":"SECRET","target_tile_id":"PRIVATE","idempotency_key":"SECRET"}),captured_at:Instant::now()};
    assert_eq!(command.combat_context(),Some((143_i64,426_i64)),"only public operation context");
    for path in ["/game/143/move","/game/-1/combat","/game/SECRET/combat","/game/143/extra/combat"] {path.clone_into(&mut command.path);assert!(command.combat_context().is_none(),"malformed/noncombat paths cannot become diagnostic text");}
    command.path="/game/143/combat".to_owned();command.body["expected_revision"]=json!(-1_i64);assert!(command.combat_context().is_none(),"invalid revision not reported as a valid request");
}
#[test]
fn cell_combat_real_envelope_preserves_typed_422_and_safe_correlation() {
    let listener=TcpListener::bind("127.0.0.1:0").expect("isolated mock gateway");let port=listener.local_addr().expect("port").port();
    let worker=thread::spawn(move || {
        let (mut socket,_)=listener.accept().expect("mock request");socket.set_read_timeout(Some(Duration::from_secs(5_u64))).expect("bounded read");let mut reader=BufReader::new(&mut socket);let mut request=String::new();reader.read_line(&mut request).expect("request line");let mut length=0_usize;
        loop {let mut header=String::new();reader.read_line(&mut header).expect("header");if header=="\r\n" {break;}
            if let Some(value)=header.strip_prefix("Content-Length:") {length=value.trim().parse::<usize>().expect("length");}}
        let mut body=vec![0_u8;length];reader.read_exact(&mut body).expect("complete body");let payload:serde_json::Value=serde_json::from_slice(&body).expect("JSON body");
        let reply=r#"{"code":"command_invalid","message":"The server rejected this order.","correlation_id":"combat-reference-143"}"#;
        socket.write_all(format!("HTTP/1.1 422 Unprocessable Entity\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",reply.len()).as_bytes()).expect("mock rejection");(request,payload)
    });
    let client=ServerClient::from_config(&ServerConfig {base_url:format!("http://127.0.0.1:{port}"),required:true}).expect("fake endpoint");let command=PreparedCommand {path:"/game/143/combat".to_owned(),body:json!({"combat_version":"ctp2-cell-combat-v1","admission_version":"ctp2-legacy-cell-admission-v1","attacker_unit_id":"warrior","target_tile_id":"athens-tile","expected_revision":426_i64,"session_id":71_i64,"command_id":"test-command","idempotency_key":"test-key"}),captured_at:Instant::now()};
    assert!(matches!(command.execute(&client),Err(GameplayError::Rejected {rejection}) if rejection.status==422_u16&&rejection.code=="command_invalid"&&rejection.correlation_id.as_deref()==Some("combat-reference-143")),"typed server rejection remains visible, not replaced by a refresh success");
    let (path,body)=worker.join().expect("mock response");assert!(path.starts_with("POST /game/143/combat "),"actual human command path, not AI scheduling");assert_eq!(body,command.body,"one complete unchanged versioned envelope");
}
