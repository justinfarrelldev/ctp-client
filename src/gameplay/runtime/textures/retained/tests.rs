//! Fileless painter counters and same-revision dependency checks.
use super::{ground,ui};
use crate::gameplay::{model::{GameState,TerrainKind},runtime::{Camera,test_support::with_canvas,textures::GameplayTextures}};
use sdl2::{pixels::Color,rect::Rect};

/// Exceptional consumers retain their exact complete immutable model owner.
fn conservative(key:&super::UiKey)->Result<&alloc::sync::Arc<GameState>,String> {
    key.content.conservative_state().ok_or_else(||"expected conservative popup-rich test consumer".to_owned())
}

#[test]
#[expect(clippy::redundant_clone,reason="Clone is the operation under test: verify two owned UI snapshots share immutable resources, not two borrowed references")]
fn cloned_ui_shares_immutable_layout_resources_instead_of_rescanning_copied_trees() {
    let original=crate::gameplay::ui_model::InGameUiModel::default();let mut copied=original.clone();
    assert!(alloc::sync::Arc::ptr_eq(&original.management.layouts,&copied.management.layouts),"retained UI keys must share resolved read-only source layouts");
    assert!(alloc::sync::Arc::ptr_eq(&original.management.advisor_layouts,&copied.management.advisor_layouts),"advisor templates share the same immutable owner too");
    assert!(alloc::sync::Arc::ptr_eq(&original.management.library.catalog,&copied.management.library.catalog),"read-only encyclopedia articles must not be copied/rescanned per frame");
    copied.management.show_fps=true;assert!(!original.management.show_fps,"independent presentation choices must not become shared mutable state");
}

#[test]
fn unchanged_ui_and_cursor_only_motion_reuse_pixels_but_visual_changes_invalidate() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        let creator=canvas.texture_creator();let mut textures=GameplayTextures::with_creator_for_test(&creator);
        let mut state=GameState::new(8_u16,8_u16,1_u8,1_u64);let camera=Camera::centered_on_selected(&state);
        let mut view=crate::gameplay::ui_model::InGameUiModel::default();let mut paints=0_u32;
        for step in 0_u8..9_u8 {
            if step==2_u8 {view.pointer=Some((31_i32,47_i32));}
            if step==6_u8 {view.context=Some(crate::gameplay::ui_model::context::ContextView {point:crate::gameplay::model::MapPoint::new(0_u16,0_u16),rect:crate::gameplay::ui_model::MenuRect {x:0_i32,y:0_i32,width:120_u32,height:120_u32},rows:Vec::new(),focused:0_usize,keyboard_focus:false});}
            if step==7_u8 {view.pointer=Some((37_i32,53_i32));}
            if step==3_u8 {state.tiles[0_usize].terrain=TerrainKind::Desert;}
            if step==4_u8 {view.management.show_fps=true;}
            canvas.set_draw_color(Color::RGB(99_u8,88_u8,77_u8));
            ui(canvas,&mut textures,&state,&view,&camera,None.into(),|target,_| {
                paints=paints.saturating_add(1_u32);target.set_draw_color(Color::RGB(12_u8,34_u8,56_u8));target.fill_rect(Rect::new(31_i32,37_i32,67_u32,79_u32)).map_err(crate::gameplay::runtime_error)
            }).map_err(|error|error.to_string())?;
            assert_eq!(canvas.draw_color(),Color::RGB(12_u8,34_u8,56_u8),"warm UI preserves the painter's terminal state, not the caller's unrelated color");
        }
        assert_eq!(paints,5_u32,"cursor-only motion must reuse UI; actual projection/options/context opening and context hover invalidate");Ok(())
    });
    assert!(result.is_ok(),"retained UI dependency contract: {result:?}");
}

#[test]
fn ui_font_mutation_and_replacement_invalidate_without_raw_pointer_lifetime_keys() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        let creator=canvas.texture_creator();let mut textures=GameplayTextures::with_creator_for_test(&creator);
        let state=GameState::new(8_u16,8_u16,1_u8,1_u64);let camera=Camera::centered_on_selected(&state);let view=crate::gameplay::ui_model::InGameUiModel::default();
        let context=sdl2::ttf::init().map_err(|error|error.to_string())?;let source=crate::gameplay::ui_model::management::typography::SourceFont::default();
        let (path,_exact)=crate::gameplay::runtime::fonts::discovery::find(None,&source).ok_or("system test font unavailable")?;
        let mut font=crate::gameplay::runtime::fonts::Font::load(&context,&path,10_u16)?;let mut paints=0_u32;
        for step in 0_u8..4_u8 {
            if step==2_u8 {font.set_style(sdl2::ttf::FontStyle::BOLD);}
            if step==3_u8 {font.set_hinting(&sdl2::ttf::Hinting::Light);}
            ui(canvas,&mut textures,&state,&view,&camera,Some(&font).into(),|_,_|{paints=paints.saturating_add(1_u32);Ok(())}).map_err(|error|error.to_string())?;
        }
        assert_eq!(paints,3_u32,"style/hint changes invalidate; unchanged font reuses pixels");
        drop(font);let replacement=crate::gameplay::runtime::fonts::Font::load(&context,&path,10_u16)?;
        ui(canvas,&mut textures,&state,&view,&camera,Some(&replacement).into(),|_,_|{paints=paints.saturating_add(1_u32);Ok(())}).map_err(|error|error.to_string())?;
        assert_eq!(paints,4_u32,"new resource cannot reuse dead font's cached layer even if native address recycles");Ok(())
    });
    assert!(result.is_ok(),"retained font lifetime: {result:?}");
}

#[test]
fn native_layer_blit_needs_no_redundant_logical_viewport_reset() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        assert!(super::Transform::capture(canvas).map_err(|error|error.to_string())?.native_copy(),"native output can copy directly without SDL logical-size/viewport resets");
        canvas.set_clip_rect(Rect::new(3_i32,5_i32,17_u32,19_u32));
        assert!(!super::Transform::capture(canvas).map_err(|error|error.to_string())?.native_copy(),"explicit clips require saved physical-copy transform");
        canvas.set_clip_rect(None);canvas.set_scale(2.0_f32,2.0_f32)?;
        assert!(!super::Transform::capture(canvas).map_err(|error|error.to_string())?.native_copy(),"non-native density must not bypass coordinate restoration");Ok(())
    });
    assert!(result.is_ok(),"native copy transform: {result:?}");
}

#[test]
fn failed_ground_paint_restores_coordinates_and_cannot_publish_a_warm_key() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        let creator=canvas.texture_creator();let mut textures=GameplayTextures::with_creator_for_test(&creator);
        let mut state=GameState::new(8_u16,8_u16,1_u8,1_u64);let camera=Camera::centered_on_selected(&state);
        canvas.set_viewport(Rect::new(3_i32,5_i32,400_u32,300_u32));canvas.set_clip_rect(Rect::new(11_i32,13_i32,80_u32,70_u32));
        let before=(canvas.logical_size(),canvas.viewport(),canvas.clip_rect());let mut paints=0_u32;
        ground(canvas,&mut textures,&state,&camera,|_,_|{paints=paints.saturating_add(1_u32);Ok(())}).map_err(|error|error.to_string())?;
        state.tiles[0_usize].terrain=TerrainKind::Desert;
        let failed=ground(canvas,&mut textures,&state,&camera,|_,_|{paints=paints.saturating_add(1_u32);Err(crate::gameplay::runtime_error("injected ground paint failure".to_owned()))});
        assert!(failed.is_err(),"errors propagate, not cached success");
        assert_eq!((canvas.logical_size(),canvas.viewport(),canvas.clip_rect()),before,"target switches restore coordinates on failure");
        ground(canvas,&mut textures,&state,&camera,|_,_|{paints=paints.saturating_add(1_u32);Ok(())}).map_err(|error|error.to_string())?;
        assert_eq!(paints,3_u32,"failed current-state pixels cannot become a warm layer");Ok(())
    });
    assert!(result.is_ok(),"retained error/coordinate scope: {result:?}");
}

#[test]
fn actual_footer_tip_changes_repaint_but_equal_unexplored_coordinates_do_not() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        let _screen=crate::gameplay::display::Scope::new((800_u32,600_u32));let creator=canvas.texture_creator();let mut textures=GameplayTextures::with_creator_for_test(&creator);let mut state=GameState::new(64_u16,48_u16,1_u8,42_u64);state.popups.clear();let camera=Camera::centered_on_selected(&state);let mut view=crate::gameplay::ui_model::InGameUiModel{status_text:"explicit fallback".to_owned(),hovered_tile:Some(crate::gameplay::model::MapPoint::new(0_u16,0_u16)),..crate::gameplay::ui_model::InGameUiModel::default()};let mut paints=0_u32;
        ui(canvas,&mut textures,&state,&view,&camera,None.into(),|_,_|{paints=paints.saturating_add(1_u32);Ok(())}).map_err(|error|error.to_string())?;view.pointer=Some((500_i32,250_i32));
        ui(canvas,&mut textures,&state,&view,&camera,None.into(),|_,_|{paints=paints.saturating_add(1_u32);Ok(())}).map_err(|error|error.to_string())?;
        assert_eq!(paints,2_u32,"raw pointer changed the actual source footer, so cannot blindly retain old tip");view.hovered_tile=Some(crate::gameplay::model::MapPoint::new(1_u16,0_u16));
        ui(canvas,&mut textures,&state,&view,&camera,None.into(),|_,_|{paints=paints.saturating_add(1_u32);Ok(())}).map_err(|error|error.to_string())?;assert_eq!(paints,2_u32,"same permission-safe Unexplored text does not need full HUD painting");Ok(())
    });assert!(result.is_ok(),"exact footer invalidation: {result:?}");
}

#[test]
fn changed_ui_reuses_owned_authoritative_state_snapshot_until_actual_state_changes() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        let _screen=crate::gameplay::display::Scope::new((800_u32,600_u32));let creator=canvas.texture_creator();let mut textures=GameplayTextures::with_creator_for_test(&creator);let mut state=GameState::new(64_u16,48_u16,1_u8,42_u64);let camera=Camera::centered_on_selected(&state);let mut view=crate::gameplay::ui_model::InGameUiModel::default();let mut paints=0_u32;
        ui(canvas,&mut textures,&state,&view,&camera,None.into(),|_,_|{paints=paints.saturating_add(1_u32);Ok(())}).map_err(|error|error.to_string())?;
        let first=conservative(textures.retained.ui.as_ref().ok_or("first UI key")?)?.tiles.as_ptr();view.status_text="changed displayed status".to_owned();let mut moved=camera;moved.pan_pixels(30_i32,10_i32);
        ui(canvas,&mut textures,&state,&view,&moved,None.into(),|_,_|{paints=paints.saturating_add(1_u32);Ok(())}).map_err(|error|error.to_string())?;
        assert_eq!(paints,2_u32,"UI/camera really repaint, not frozen to avoid deep copies");assert!(core::ptr::eq(first,conservative(textures.retained.ui.as_ref().ok_or("changed UI key")?)?.tiles.as_ptr()),"unchanged owned authoritative snapshot must not deep clone on HUD-only damage");
        let captured=alloc::sync::Arc::clone(conservative(textures.retained.ui.as_ref().ok_or("captured old key")?)?);let old_gold=captured.gold;state.gold=state.gold.saturating_add(1_i32);
        ui(canvas,&mut textures,&state,&view,&moved,None.into(),|_,_|{paints=paints.saturating_add(1_u32);Ok(())}).map_err(|error|error.to_string())?;
        assert_eq!(captured.gold,old_gold,"new receipt cannot mutate previously owned snapshot");assert_eq!(conservative(textures.retained.ui.as_ref().ok_or("new receipt key")?)?.gold,state.gold,"actual metadata invalidation captures new state");Ok(())
    });assert!(result.is_ok(),"live authoritative snapshot reuse: {result:?}");
}

#[test]
fn camera_motion_below_actual_radar_pixel_changes_does_not_repaint_hud() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        let _screen=crate::gameplay::display::Scope::new((800_u32,600_u32));let creator=canvas.texture_creator();let mut textures=GameplayTextures::with_creator_for_test(&creator);
        let state=GameState::new(64_u16,48_u16,1_u8,42_u64);let camera=Camera::centered_on_selected(&state);let view=crate::gameplay::ui_model::InGameUiModel::default();let projection=crate::gameplay::runtime::radar::Projection::new(&state).ok_or("chart projection")?;
        let moved=(1_i32..20_i32).find_map(|delta|{let mut moved=camera;moved.pan_pixels(delta,0_i32);(projection.viewports(&camera)==projection.viewports(&moved)).then_some(moved)}).ok_or("subpixel radar step")?;
        let mut paints=0_u32;
        for current in [camera,moved] {ui(canvas,&mut textures,&state,&view,&current,None.into(),|_,_|{paints=paints.saturating_add(1_u32);Ok(())}).map_err(|error|error.to_string())?;}
        assert_eq!(paints,1_u32,"map pan only dirties HUD when its actual clipped radar pixels change");Ok(())
    });
    assert!(result.is_ok(),"radar-only camera dependency: {result:?}");
}

#[test]
fn unchanged_ground_does_not_resubmit_static_geometry_but_exact_changes_repaint() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        let creator=canvas.texture_creator();let mut textures=GameplayTextures::with_creator_for_test(&creator);
        let mut state=GameState::new(8_u16,8_u16,1_u8,1_u64);let mut camera=Camera::centered_on_selected(&state);let mut paints=0_u32;
        for step in 0_u8..6_u8 {
            if step==2_u8 {state.tiles[0_usize].terrain=TerrainKind::Desert;}
            if step==3_u8 {camera.pan_pixels(7_i32,11_i32);}
            if step==4_u8 {canvas.set_clip_rect(Rect::new(3_i32,5_i32,400_u32,300_u32));}
            ground(canvas,&mut textures,&state,&camera,|target,_| {
                paints=paints.saturating_add(1_u32);target.set_draw_color(Color::RGB(12_u8,34_u8,56_u8));target.fill_rect(Rect::new(31_i32,37_i32,67_u32,79_u32)).map_err(crate::gameplay::runtime_error)
            }).map_err(|error|error.to_string())?;
        }
        assert_eq!(paints,4_u32,"only initial/same-revision terrain/camera/clip changes repaint; warm frames must not run the painter");
        Ok(())
    });
    assert!(result.is_ok(),"retained ground dependency contract: {result:?}");
}
