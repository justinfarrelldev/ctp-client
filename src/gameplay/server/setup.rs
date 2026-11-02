//! One server-authoritative setup attempt; no automatic restart, rule substitution or cleanup.
use super::{ServerClient,ServerGameplaySession,LoginResponse,AI_COUNTRIES,json_i64,roster::PlayerRoster};
use crate::gameplay::{GameplayError,runtime_error,setup::GameSetup};
use serde_json::{Value,json};
use std::time::{SystemTime,UNIX_EPOCH};

#[cfg(test)]
#[path = "setup/logging_tests.rs"]
mod logging_tests;

/// Fixed source route and bounded public failure; transport details may contain credentials.
fn failure(stage:&'static str,error:GameplayError)->GameplayError {
    let (status,message)=match error {
        GameplayError::Rejected {rejection}=>(Some(rejection.status),if rejection.code=="command_rejected"{"The server refused this setup request.".to_owned()}else{rejection.message}),
        GameplayError::Runtime {..}=>(None,"The server request could not complete. Check that the server is running, then try again.".to_owned()),
        GameplayError::Asset {..}=>(None,"The server returned an invalid setup response.".to_owned()),
        setup@GameplayError::Setup {..}=>return setup,
    };
    log::warn!("Game setup failed stage={stage} http_status={} reason={message}",status.map_or_else(||"unavailable".to_owned(),|status|status.to_string()));
    GameplayError::Setup {stage:stage.to_owned(),status,message}
}
/// An admission429 may retry the same body under the existing bounded policy;
/// semantic rejection/transport loss never creates a second setup or another country.
fn post(client:&ServerClient,path:&'static str,body:&Value)->Result<Value,GameplayError> {
    if log::log_enabled!(log::Level::Warn) {
        if let Some(settings)=logged_settings(path,body) {
            log::warn!("Game setup request stage={path} settings={settings}");
        }
    }
    client.post_json(path,body).map_err(|error|failure(path,error))
}
/// Copies actual outgoing settings without authentication or routing identities.
fn logged_settings(path:&str,body:&Value)->Option<Value> {
    /* Diagnostics are a client-only addition, not a retail UI or rule change.
     * internal/game/create_game.go::CreateGameArgs and the update_style,
     * select_country, add_ai and start_game endpoints in the read-only server
     * consume these exact payloads. Keep every non-identity field (including
     * the complete rules_json array), without translating labels, inserting
     * omitted server defaults or claiming these requested values are accepted.
     * Allowlist routes so account/password bodies never reach this warning.
     * JSON serialization escapes user text onto one line and preserves types;
     * log once per logical request, before transport's immutable 429 retries.
     */
    if !matches!(path,"/game/create_game"|"/game/update_style"|"/game/select_country"|"/game/add_ai"|"/game/start_game") {return None;}
    let mut settings=body.as_object()?.clone();
    for identity in ["session_id","owner_account_id","game_id"] {settings.remove(identity);}
    Some(Value::Object(settings))
}
/// Creates the documented local game using the complete requested participant count.
pub(super) fn bootstrap(client:&ServerClient,setup:&GameSetup)->Result<ServerGameplaySession,GameplayError> {
    setup.validate()?;
    client.check_health().map_err(|error|failure("/health",error))?;
    let account_name=if setup.leader_name.trim().is_empty(){"CTP Player"}else{setup.leader_name.trim()};
    let login=login(client,account_name)?;
    /* Released spnewgamescreen.cpp::spnewgamescreen_startPress -> CivApp::
     * PostStartGameAction/StartGameAction::Execute -> gs/utility/gameinit.cpp
     * reads selected ProfileDB settings, not constructor defaults. Source
     * english/uidata/layouts/spnewgame.ldl::SPNewGameWindow.StartButton starts
     * the whole setup. Server d05750d internal/game/{create_game,endpoints,
     * player_endpoints}.go consume this create -> update_style -> select_country ->
     * add_ai -> start_game, using the same session/game. rules_json is an array,
     * map_size/map_shape are top-level update_style fields, and leader_name is
     * a player field, NOT account identity. Empty leader explicitly requests
     * the civilization default; the generic account name is not that default.
     * Omit starting_gold: do not overwrite the server's default/difficulty
     * starting economy with zero. No local world/rule evaluation, guessed seed,
     * post-rejection substitutions, automatic replay or destructive cleanup.
     */
    let game=post(client,"/game/create_game",&json!({"session_id":login.session_id,"owner_account_id":login.account_id,"name":format!("{account_name}'s Local Game"),"style":"sequential","starting_settlers":1_i32,"rules_json":setup.rules(),"map_shape":setup.map_shape,"is_public":false,"is_locked":true,"password_protected":false}))?;
    let game_id=json_i64(&game,"id").map_err(|error|failure("/game/create_game",error))?;
    post(client,"/game/update_style",&json!({"session_id":login.session_id,"game_id":game_id,"style":"sequential","map_size":setup.map_size,"map_shape":setup.map_shape}))?;
    post(client,"/game/select_country",&json!({"session_id":login.session_id,"game_id":game_id,"country":setup.country,"leader_name":setup.leader_name}))?;
    for (index,country) in AI_COUNTRIES.iter().filter(|country|**country!=setup.country).take(usize::from(setup.empire_count.saturating_sub(1_u8))).enumerate() {post(client,"/game/add_ai",&json!({"session_id":login.session_id,"game_id":game_id,"country":country,"name":format!("AI {}",index.saturating_add(1_usize))}))?;}
    let started=post(client,"/game/start_game",&json!({"session_id":login.session_id,"game_id":game_id}))?;
    let mut roster=PlayerRoster::from_game(&started,game_id,login.account_id).unwrap_or_else(|| {
        log::warn!("Original foreign player colors unavailable: start response lacks a complete bounded public roster");PlayerRoster::default().for_account(login.account_id)
    });
    let projection=client.fetch_resync_projection(game_id,login.session_id).map_err(|error|failure("/game/events",error))?;
    if let Some(received)=PlayerRoster::from_projection(&projection.interface){roster=received.for_account(login.account_id);}
    Ok(ServerGameplaySession {game_id,session_id:login.session_id,account_id:login.account_id,projection:Some(projection),roster})
}
/// Unique ephemeral login, retaining exact stage on failures without logging credentials.
fn login(client:&ServerClient,leader_name:&str)->Result<LoginResponse,GameplayError> {
    let suffix=SystemTime::now().duration_since(UNIX_EPOCH).map_err(|error|failure("/account/create_account",runtime_error(error.to_string())))?.as_nanos();
    let email=format!("ctp-client-{suffix}@local.invalid");let password=format!("ctp-client-{suffix}");
    post(client,"/account/create_account",&json!({"account":{"email":email,"name":leader_name,"experience_level":2_i32,"location":"Local","info":"Temporary local client account"},"password":password}))?;
    let response=post(client,"/account/login",&json!({"email":email,"password":password}))?;
    serde_json::from_value(response).map_err(|error|failure("/account/login",crate::gameplay::asset_error(error.to_string())))
}
