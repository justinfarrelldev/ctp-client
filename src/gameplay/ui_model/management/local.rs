//! Local manager interactions, separate from authoritative command submission.
use super::{ManagementUi,ManagerIntent,ManagerKind,Motion,audio_options,display_options,selection,chart};

/// Applies presentation-only interactions; submissions/opening require the runtime.
pub(super) fn apply(ui:&mut ManagementUi,intent:ManagerIntent)->bool {
    if intent==ManagerIntent::Close {ui.close();return true;}
    let Some(view)=ui.view.as_mut() else {return false;};
    match intent {
        ManagerIntent::Select(key,value) if matches!(key.as_str(),"display-mode"|"ui-scale"|"show-fps"|"camera-acceleration")=>display_options::apply(&mut ui.display_mode,&mut ui.ui_scale,&mut ui.show_fps,&mut ui.camera_acceleration,view.kind,&key,&value),
        ManagerIntent::Select(key,value) if key.starts_with("audio:")=>audio_options::apply(&mut ui.audio,&mut ui.audio_track,view,&key,&value),
        ManagerIntent::Select(key,value)=>selection::apply(view,key,value),
        ManagerIntent::EditCaret(offset,extend)=>{ui.editor.set_caret(&ui.library.query,offset,extend);ui.focused=Some("SearchWord".to_owned());true},
        ManagerIntent::Focus(id)=>{if id=="SearchWord" {ui.editor.move_caret(&ui.library.query,Motion::End,false);}ui.focused=Some(id);true},
        ManagerIntent::LibrarySort=>{ui.library.sort_by_age = !ui.library.sort_by_age;ui.library.index_open=true;view.scroll.remove("IndexSheet");true},
        ManagerIntent::LibraryCategory(category)=>{ui.library.set_category(category);ui.editor.reset(&ui.library.query);ui.focused=None;view.scroll.remove("IndexSheet");true},
        ManagerIntent::ChartArticle(id) if view.kind==ManagerKind::Library=>{
            if !ui.library.navigate(&id) {return false;}
            view.selections.insert("article".to_owned(),id);view.selections.insert("tab:Tabs".to_owned(),"Gameplay".to_owned());chart::reset(view);view.scroll.clear();ui.focused=None;true
        },
        ManagerIntent::Article(id) if view.kind==ManagerKind::Library=>{
            let changed=ui.library.navigate(&id);if changed {ui.focused=None;chart::reset(view);view.selections.insert("article".to_owned(),id);view.scroll.clear();}changed
        },
        ManagerIntent::LibraryBack=>{let changed=ui.library.go_back();if changed {chart::reset(view);view.scroll.clear();}changed},
        ManagerIntent::LibraryForward=>{let changed=ui.library.go_forward();if changed {chart::reset(view);view.scroll.clear();}changed},
        ManagerIntent::Transport(_)|ManagerIntent::Close|ManagerIntent::Custom(_)|ManagerIntent::Open(_)|ManagerIntent::ForCity(..)|ManagerIntent::ContactDetails(_)|ManagerIntent::Dialog(_)|ManagerIntent::Append(_)|ManagerIntent::Submit(_)|ManagerIntent::Article(_)|ManagerIntent::ChartArticle(_)|ManagerIntent::Scroll(_,_)|ManagerIntent::ScrollTo(_,_)|ManagerIntent::BeginScroll(_)|ManagerIntent::SetValue(..)|ManagerIntent::BeginValue(..)=>false,
    }
}
