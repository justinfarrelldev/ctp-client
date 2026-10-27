//! Original audio popup descriptors and local preferences, independent of receipts.

use super::{ManagementUi, ManagerIntent, ManagerKind, ManagerView, ManagerWidget};
use crate::gameplay::assets::layout::LayoutNode;
use crate::gameplay::audio::options::AudioOptions;

/* Released ctp2_source/ctp2_code/ui/interface/musicscreen.cpp::
 * musicscreen_Initialize/displayMyWindow/checkPress/acceptPress and
 * musictrackscreen.cpp::{musictrackscreen_Initialize,MusicTrackListCallback,
 * musictrackscreen_acceptPress} wire distinct music and track popups.
 * ctp2/ctp2_data/english/uidata/layouts/musicscreen.ldl::MusicScreen
 * (260x260, Name, SelectTrackButton, AutoRepeatSwitch/RandomOrderSwitch/
 * MusicOnSwitch, MS_TOGGLESWITCH upba2317/18) and MusicTrackScreen
 * (235x194, TrackList177x100, MusicTrackListItem20px, TrackNames) supply
 * all positions, faces, art and labels. c3_PopupWindow::AddClose supplies Close.
 * soundscreen.cpp::{soundscreen_Initialize,soundscreen_sfxSlide,
 * soundscreen_voiceSlide,soundscreen_musicSlide,soundscreen_exitPress}
 * and sound.ldl::SoundWindow/SFXSlider/VoiceSlider/MusicSlider supply the
 * zero-to-ten volume controls. Installed LDL is read-only, scaling unchanged.
 * Live application on explicit controls matches the existing client shell's
 * QoL policy, rather than retail's deferred music accept/restart. No server
 * command or world-state replacement owns these presentation preferences.
 */
/// Restores runtime-created list type and hides nonvisual LDL data/templates.
pub(super) fn configure(kind: ManagerKind, root: &mut LayoutNode) {
    if kind == ManagerKind::MusicTrack {
        root.children.retain(|node| !matches!(node.name.as_str(), "TrackNames" | "MusicTrackListItem"));
        super::fidelity::set(root, "TrackList", &[("objecttype", "ctp2_ListBox")]);
    }
}

/// Distinct source navigation and toggle identities, shared with accessibility.
pub(super) fn binding(ui: &ManagementUi, kind: ManagerKind, path: &str) -> Option<ManagerIntent> {
    if kind == ManagerKind::Music && path == "SelectTrackButton" {
        return Some(ManagerIntent::Open(ManagerKind::MusicTrack));
    }
    let enabled = match (kind, path) {
        (ManagerKind::Music, "AutoRepeatSwitch") => ui.audio.music.auto_repeat,
        (ManagerKind::Music, "RandomOrderSwitch") => ui.audio.music.random_order,
        (ManagerKind::Music, "MusicOnSwitch") => ui.audio.music.music_enabled,
        (ManagerKind::Sound, "SFXSlider" | "MusicSlider") => return Some(ManagerIntent::Select(format!("audio:{path}"), volume(&ui.audio, path)?.to_string())),
        _ => return None,
    };
    Some(ManagerIntent::Select(format!("audio:{path}"), (!enabled).to_string()))
}

/// Validates local semantic requests; malformed values cannot touch preferences.
pub(super) fn apply(options: &mut AudioOptions, track: &mut Option<usize>, view: &mut ManagerView, key: &str, value: &str) -> bool {
    let kind = view.kind;
    let Some(path) = key.strip_prefix("audio:") else { return false; };
    if kind == ManagerKind::Sound {
        let Ok(level) = value.parse::<i32>() else { return false; };
        if !(0_i32..=10_i32).contains(&level) { return false; }
        match path {
            "SFXSlider" => options.sound.sound_volume = level,
            "MusicSlider" => options.sound.music_volume = level,
            _ => return false,
        }
        return true;
    }
    if kind == ManagerKind::MusicTrack && path == "track" {
        let Ok(selected) = value.parse::<usize>() else { return false; };
        if !(1_usize..=10_usize).contains(&selected) { return false; }
        options.music.selected_track = selected;
        *track = Some(selected);
        view.selections.insert(key.to_owned(), value.to_owned());
        return true;
    }
    if kind != ManagerKind::Music { return false; }
    let Ok(enabled) = value.parse::<bool>() else { return false; };
    match path {
        "AutoRepeatSwitch" => options.music.auto_repeat = enabled,
        "RandomOrderSwitch" => options.music.random_order = enabled,
        "MusicOnSwitch" => options.music.music_enabled = enabled,
        _ => return false,
    }
    true
}

/// Original labels, selected switch art and current volume thumbs share live state.
pub(super) fn decorate(ui: &ManagementUi, kind: ManagerKind, widgets: &mut [ManagerWidget]) {
    for widget in widgets.iter_mut() {
        if kind == ManagerKind::Music {
            let choice = match widget.id.as_str() {
                "AutoRepeatSwitch" => Some((ui.audio.music.auto_repeat, "str_tbl_ldl_Auto_Repeat_On", "str_tbl_ldl_Auto_Repeat_Off")),
                "RandomOrderSwitch" => Some((ui.audio.music.random_order, "str_tbl_ldl_Random_Order_On", "str_tbl_ldl_Random_Order_Off")),
                "MusicOnSwitch" => Some((ui.audio.music.music_enabled, "str_ldl_Music_On", "str_ldl_Music_Off")),
                _ => None,
            };
            if let Some((on, yes, no)) = choice {
                widget.selected = on;
                ui.book.label(if on { yes } else { no }).clone_into(&mut widget.label);
            }
        }
    }
    if kind != ManagerKind::Sound { return; }
    // Voice playback is not integrated: retain its source art but no enabled no-op.
    if let Some(voice) = widgets.iter_mut().find(|widget| widget.id == "VoiceSlider") {
        voice.unavailable = Some("Voice playback is not yet integrated".to_owned());
    }
    for path in ["SFXSlider", "VoiceSlider", "MusicSlider"] {
        let Some(level) = volume(&ui.audio, path) else { continue; };
        let Some(rect) = widgets.iter().find(|widget| widget.id == path).map(|widget| widget.rect) else { continue; };
        if let Some(thumb) = widgets.iter_mut().find(|widget| widget.id == format!("{path}/thumb")) {
            let offset = rect.width.saturating_sub(thumb.rect.width).saturating_mul(u32::try_from(level.clamp(0_i32, 10_i32)).unwrap_or(0_u32)).saturating_add(5_u32).div_euclid(10_u32);
            thumb.rect.x = rect.x.saturating_add(i32::try_from(offset).unwrap_or(0_i32));
        }
    }
}

/// Actual source track IDs remain one-based, never translated through row position.
pub(super) fn tracks(ui: &ManagementUi) -> Vec<(String, String)> {
    (1_usize..=10_usize).map(|track| (track.to_string(), ui.book.label(&format!("str_tbl_ldl_Music_Track_{track}")).to_owned())).collect()
}

/// Reads one local source volume for native pointer/keyboard and accessibility.
pub fn volume(options: &AudioOptions, path: &str) -> Option<i32> {
    match path {
        "SFXSlider" => Some(options.sound.sound_volume),
        "VoiceSlider" => Some(options.sound.voice_volume),
        "MusicSlider" => Some(options.sound.music_volume),
        _ => None,
    }
}
