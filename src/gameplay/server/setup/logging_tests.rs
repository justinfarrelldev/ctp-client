//! Fileless coverage of exact setup diagnostics and credential exclusion.
use super::logged_settings;
use serde_json::json;

#[test]
fn setup_diagnostics_preserve_every_setting_without_identity_fields() {
    let settings=json!({"rules_json":[{"name":"difficulty","value":0_i32},{"nested":[false,null,"é\nleader"]}],"starting_settlers":1_i32,"map_shape":"earth","is_public":false,"leader_name":"雪"});
    for route in ["/game/create_game","/game/update_style","/game/select_country","/game/add_ai","/game/start_game"] {
        let mut body=settings.clone();
        body["session_id"]=json!("secret-session");
        body["owner_account_id"]=json!(7_i64);
        body["game_id"]=json!(44_i64);
        assert_eq!(logged_settings(route,&body),Some(settings.clone()),"all settings must retain exact JSON types and values for {route}");
        assert_eq!(body["session_id"],json!("secret-session"),"diagnostics must not mutate the request");
    }
}

#[test]
fn account_and_unknown_requests_never_enter_setup_diagnostics() {
    for route in ["/account/login","/account/create_account","/game/unknown"] {
        assert_eq!(logged_settings(route,&json!({"email":"private","password":"secret"})),None,"non-setup bodies must never be logged");
    }
    assert_eq!(logged_settings("/game/start_game",&json!({"session_id":11_i64,"game_id":44_i64})),Some(json!({})),"starting without extra settings remains visible without credentials");
    assert_eq!(logged_settings("/game/create_game",&json!(null)),None,"malformed non-object payload is not a setup diagnostic");
}
