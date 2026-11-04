//! Immutable command envelope kept intact across transport retries.
/// In-memory metadata checks and isolated HTTP combat rejection forwarding.
#[cfg(test)]
mod tests;
use serde_json::{Value, json};
use super::{ServerClient, ServerCommandResponse, ServerGameplaySession, unique_client_key};
use crate::gameplay::{GameplayError, runtime_error};

/// One exact user operation. A retry never changes revision, command or key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreparedCommand {
    /// Exact gameplay endpoint path.
    pub path: String,
    /// Complete immutable authenticated body.
    pub body: Value,
    /// Local monotonic capture time for queue/admission diagnostics; never serialized.
    pub captured_at:std::time::Instant,
}
impl PreparedCommand {
    /// Captures the operation and shared envelope exactly once.
    ///
    /// # Errors
    /// Rejects non-object payloads, invalid routes and oversized requests.
    pub fn new(session:&ServerGameplaySession, route:&str, payload:Value)->Result<Self,GameplayError> {
        if !(super::interface::LegalAction { route:route.to_owned(), ..super::interface::LegalAction::default() }).http_supported() { return Err(runtime_error("unsupported command route".to_owned())); }
        let Value::Object(mut body)=payload else { return Err(runtime_error("command payload must be an object".to_owned())); };
        let key=unique_client_key(route)?;
        body.insert("session_id".to_owned(),json!(session.session_id));
        body.insert("expected_revision".to_owned(),json!(session.revision()));
        body.insert("idempotency_key".to_owned(),json!(key));
        body.insert("command_id".to_owned(),json!(format!("ctp-client-{key}")));
        let body=Value::Object(body);
        if body.to_string().len() > 0x0004_0000_usize { return Err(runtime_error("command exceeds server's 256 KiB limit".to_owned())); }
        Ok(Self { path:format!("/game/{}/{route}",session.game_id),body,captured_at:std::time::Instant::now() })
    }

    /// Public game/revision context only; never log sessions, payloads or keys.
    fn combat_context(&self)->Option<(i64,i64)> {
        let game=self.path.strip_prefix("/game/")?.strip_suffix("/combat")?.parse::<i64>().ok()?;
        let revision=self.body["expected_revision"].as_i64()?;
        (game>0_i64&&revision>=0_i64).then_some((game,revision))
    }

    /// Executes this exact envelope; caller retains it if the response is lost.
    ///
    /// # Errors
    /// Returns transport, server rejection or inconsistent receipt errors.
    pub fn execute(&self, client:&ServerClient)->Result<ServerCommandResponse,GameplayError> {
        let context=self.combat_context();
        if let Some((game,revision))=context {log::info!("Open CTP game #{game} combat submission: expected_revision {revision}");}
        let value=match client.post_json(&self.path,&self.body) {
            Ok(value)=>value,
            Err(crate::gameplay::GameplayError::Rejected {rejection})=>{
                if let Some((game,revision))=context {log::warn!("Open CTP game #{game} combat rejected: expected_revision {revision}, HTTP {}",rejection.status);}
                return Err(crate::gameplay::GameplayError::Rejected {rejection});
            },
            Err(error)=>return Err(error),
        };
        let response:ServerCommandResponse=serde_json::from_value(value).map_err(|error| runtime_error(format!("invalid command receipt: {error}")))?;
        if response.revision < 0 || !response.viewer_projection.as_ref().is_some_and(|projection| projection.revision == response.revision && projection.turn > 0) { return Err(runtime_error("command receipt is missing a consistent viewer snapshot".to_owned())); }
        Ok(response)
    }
}
