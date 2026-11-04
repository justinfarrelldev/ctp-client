//! Source volume sliders share exact local values with accessible descriptors.

use sdl2::{event::Event, keyboard::Keycode, mouse::MouseButton};
use crate::gameplay::{model::GameState, ui_model::{InGameUiModel, management::{ManagerIntent, ManagerKind, audio_options}}};

/* Released ui/interface/soundscreen.cpp::{soundscreen_Initialize,
 * soundscreen_sfxSlide,soundscreen_voiceSlide,soundscreen_musicSlide} constructs
 * C3Slider callbacks from english/uidata/layouts/sound.ldl::SoundWindow:
 * SFXSlider/VoiceSlider/MusicSlider maxxval10, thumb width9. Its callbacks apply
 * immediately. Native mouse/keyboard and semantic Select use the same bounded
 * preference, not a server SetValue revision or hidden gameplay command.
 */
/// Captures only audio sliders; all other manager controls keep their owners.
pub(super) fn consume(event: &Event, ui: &mut InGameUiModel, state: &GameState) -> bool {
    if ui.management.view.as_ref().is_none_or(|view| view.kind != ManagerKind::Sound) { return false; }
    if let Some((key, _)) = ui.management.scroll_drag.clone().filter(|capture| capture.0.starts_with("audio:")) {
        match *event {
            Event::MouseMotion { x, .. } => seek(ui, state, &key, x),
            Event::MouseButtonUp { mouse_btn: MouseButton::Left, x, .. } => {
                seek(ui, state, &key, x);
                ui.management.scroll_drag = None;
                ui.sound_requests.push(crate::gameplay::audio::SoundRequest::SliderDown);
            }
            Event::KeyDown { keycode: Some(Keycode::ESCAPE), .. } => ui.management.scroll_drag = None,
            _ => {}
        }
        return true;
    }
    match *event {
        Event::MouseButtonDown { mouse_btn: MouseButton::Left, x, y, .. } => {
            let Some(owner) = ui.management.widgets(state).into_iter().find(|widget| widget.intent.is_some() && audio_options::volume(&ui.management.audio, &widget.id).is_some() && widget.rect.contains(x, y)) else { return false; };
            let key = format!("audio:{}", owner.id);
            ui.management.focused = Some(owner.id);
            ui.management.scroll_drag = Some((key.clone(), 0_i32));
            seek(ui, state, &key, x);
            true
        }
        Event::KeyDown { keycode: Some(code), .. } => {
            let Some(path) = ui.management.focused.clone() else { return false; };
            let Some(current) = audio_options::volume(&ui.management.audio, &path) else { return false; };
            let value = match code {
                Keycode::LEFT | Keycode::DOWN => current.saturating_sub(1_i32),
                Keycode::RIGHT | Keycode::UP => current.saturating_add(1_i32),
                Keycode::HOME => 0_i32,
                Keycode::END => 10_i32,
                _ => return false,
            };
            ui.management.apply_local(ManagerIntent::Select(format!("audio:{path}"), value.clamp(0_i32, 10_i32).to_string()));
            ui.sound_requests.push(crate::gameplay::audio::SoundRequest::SliderUp);
            true
        }
        _ => false,
    }
}

/// Inverts the actual nine-pixel thumb travel, including the final release.
fn seek(ui: &mut InGameUiModel, state: &GameState, key: &str, x: i32) {
    let Some(path) = key.strip_prefix("audio:") else { return; };
    let Some(owner) = ui.management.widgets(state).into_iter().find(|widget| widget.id == path) else { return; };
    let travel = i32::try_from(owner.rect.width.saturating_sub(9_u32)).unwrap_or(1_i32).max(1_i32);
    let offset = x.saturating_sub(owner.rect.x).saturating_sub(4_i32).clamp(0_i32, travel);
    let value = offset.saturating_mul(10_i32).saturating_add(travel.div_euclid(2_i32)).div_euclid(travel);
    let changed = audio_options::volume(&ui.management.audio, path) != Some(value);
    ui.management.apply_local(ManagerIntent::Select(key.to_owned(), value.to_string()));
    if changed { ui.sound_requests.push(crate::gameplay::audio::SoundRequest::SliderUp); }
}
