//! Released radar switches share native/accessibility rectangles and move only UI state.
use sdl2::pixels::PixelFormatEnum;
use crate::gameplay::{assets::{pixel::{expand5,expand6},tile::PixelFormat},runtime::{test_support::with_canvas,textures::GameplayTextures}};
use crate::gameplay::{model::{GameState,MapPoint},ui_model::{ControlPanelTab,InGameUiModel},runtime::{Camera,MovementInputState,controls}};

#[test]
fn radar_source_switches_are_accessible_and_minimize_moves_only_the_header() {
    let _scope=crate::gameplay::display::Scope::new((800_u32,600_u32));let mut state=GameState::new(64_u16,128_u16,1_u8,9_u64);state.popups.clear();let mut ui=InGameUiModel::default();let mut camera=Camera::centered_on_selected(&state);let before=camera;let mut movement=MovementInputState::default();let canonical=(state.units.clone(),state.cities.clone(),state.viewer.clone(),state.selected_unit,state.selected_city);
    for (label,x) in [("Radar Units",12_i32),("Radar Cities",36_i32),("Radar Borders",60_i32),("Radar Filter",84_i32),("Radar Trade",108_i32),("Radar Terrain",132_i32),("Radar Minimize",159_i32)] {
        let control=controls::panel_controls(&state,ControlPanelTab::Unit).into_iter().find(|control|control.label==label).expect("original radar switch must be discoverable");
        assert_eq!((control.rect.x,control.rect.y,control.rect.width,control.rect.height),(x,392_i32,24_u32,20_u32),"runtime Initialize overrides LDL X/width, retaining one source row");assert!(control.enabled,"local preference is not an unimplemented engine command");
        assert_eq!(controls::intent_at(&state,ControlPanelTab::Unit,x.saturating_add(3_i32),395_i32),Some(control.intent),"actual native dispatch uses the same switch rectangle");
        assert!(controls::apply_intent(control.intent,&mut state,&mut ui,&mut camera,&mut movement,None).is_none(),"a preference never exits gameplay");assert_eq!(camera,before,"no selection/centering/order from radar preferences");
    }
    let minimized=controls::panel_controls(&state,ControlPanelTab::Unit).into_iter().find(|control|control.label=="Radar Minimize").expect("restore switch remains accessible");assert_eq!(minimized.rect.y,578_i32,"source MinimizeCallback moves222px window down186px, leaving36px strip");
    assert!(!crate::gameplay::runtime::layout::click_in_non_map_ui(&state,100_i32,450_i32),"minimizing exposes the underlying world, not an invisible full-size UI shield");
    assert!(controls::apply_intent(minimized.intent,&mut state,&mut ui,&mut camera,&mut movement,None).is_none(),"restore only changes local radar state");assert_eq!(controls::panel_controls(&state,ControlPanelTab::Unit).into_iter().find(|control|control.label=="Radar Units").map(|control|control.rect.y),Some(392_i32),"restore source position");assert_eq!(camera,before,"restoration preserves current camera/zoom");assert!(state.in_bounds(MapPoint::new(0_u16,0_u16)),"canonical map remains intact");
    let trade=controls::panel_controls(&state,ControlPanelTab::Unit).into_iter().find(|control|control.label=="Radar Trade").expect("source trade preference");assert!(controls::apply_intent(trade.intent,&mut state,&mut ui,&mut camera,&mut movement,None).is_none(),"preference does not become a guessed trade command");assert!(ui.status_text.contains("route-cell geometry")&&ui.status_text.contains("unavailable"),"missing server route-cell observations are explicit, not a fake empty route census");
    for (x,y,expected_minimized) in [(162_i32,395_i32,true),(162_i32,581_i32,false)] {for down in [true,false] {let event=if down {sdl2::event::Event::MouseButtonDown {timestamp:0_u32,window_id:0_u32,which:0_u32,mouse_btn:sdl2::mouse::MouseButton::Left,clicks:1_u8,x,y}}else{sdl2::event::Event::MouseButtonUp {timestamp:0_u32,window_id:0_u32,which:0_u32,mouse_btn:sdl2::mouse::MouseButton::Left,clicks:1_u8,x,y}};assert!(super::super::handle_event(&event,&mut state,&mut ui,&mut camera,&mut movement,None).is_none(),"actual switch press/release never exits or issues a map gesture");if !down {assert_eq!(state.filters.radar_options.minimized,expected_minimized,"each actual matching release changes the moved window exactly once");}}}
    assert!(!state.filters.radar_options.minimized,"actual native click minimizes then restores the moved strip");assert_eq!((state.units,state.cities,state.viewer,state.selected_unit,state.selected_city),canonical,"preferences and their moved-button releases leave all canonical data/selection untouched");assert_eq!(camera,before,"native minimize/restore cannot also pan the radar/world");
}

/// Actual `aui_Switch` callbacks commit on a matching release, not the initial press.
#[test]
fn radar_native_switch_release_ownership_cancels_outside_focus_hide_and_duplicate_input() {
    let _scope=crate::gameplay::display::Scope::new((800_u32,600_u32));let mut state=GameState::new(24_u16,18_u16,1_u8,9_u64);state.popups.clear();let mut ui=InGameUiModel::default();let mut camera=Camera::centered_on_selected(&state);let before=camera;let mut input=MovementInputState::default();
    let down=|x,y,clicks|sdl2::event::Event::MouseButtonDown {timestamp:0_u32,window_id:0_u32,which:0_u32,mouse_btn:sdl2::mouse::MouseButton::Left,clicks,x,y};let up=|x,y|sdl2::event::Event::MouseButtonUp {timestamp:0_u32,window_id:0_u32,which:0_u32,mouse_btn:sdl2::mouse::MouseButton::Left,clicks:1_u8,x,y};
    assert!(super::super::handle_event(&down(15_i32,395_i32,1_u8),&mut state,&mut ui,&mut camera,&mut input,None).is_none(),"press owns UI only");assert!(state.filters.radar_options.units,"original aui_Switch does not toggle its state on grab");
    assert!(super::super::handle_event(&up(300_i32,300_i32),&mut state,&mut ui,&mut camera,&mut input,None).is_none(),"outside release cancels");assert!(state.filters.radar_options.units,"dragging off a source switch is cancellation, not activation or a map drop");
    for event in [down(15_i32,395_i32,1_u8),up(15_i32,395_i32),up(15_i32,395_i32),down(15_i32,395_i32,2_u8),up(15_i32,395_i32)] {assert!(super::super::handle_event(&event,&mut state,&mut ui,&mut camera,&mut input,None).is_none(),"one activation per real source click");}assert!(!state.filters.radar_options.units,"duplicate releases/double-click notification do not toggle again");
    for interruption in [sdl2::event::Event::Window {timestamp:0_u32,window_id:0_u32,win_event:sdl2::event::WindowEvent::FocusLost},sdl2::event::Event::Window {timestamp:0_u32,window_id:0_u32,win_event:sdl2::event::WindowEvent::Leave}] {
        assert!(super::super::handle_event(&down(15_i32,395_i32,1_u8),&mut state,&mut ui,&mut camera,&mut input,None).is_none(),"grab");assert!(super::super::handle_event(&interruption,&mut state,&mut ui,&mut camera,&mut input,None).is_none(),"interruption cancels ownership");assert!(super::super::handle_event(&up(15_i32,395_i32),&mut state,&mut ui,&mut camera,&mut input,None).is_none(),"late release inert");assert!(!state.filters.radar_options.units,"no toggle across lost capture");
    }
    assert!(super::super::handle_event(&down(15_i32,395_i32,1_u8),&mut state,&mut ui,&mut camera,&mut input,None).is_none(),"grab before hide");state.filters.radar=false;assert!(super::super::handle_event(&up(15_i32,395_i32),&mut state,&mut ui,&mut camera,&mut input,None).is_none(),"hidden switch loses capture");assert!(!state.filters.radar_options.units,"hidden controls cannot activate");assert_eq!(camera,before,"all pointer-owned preference gestures stay out of map navigation");
}

/// Scale16 starts its source scan at zero, not an added destination half pixel.
#[test]
fn radar_nearest_source_scan_matches_original_left_edge_phase() {
    let mut state=super::super::minimap_tests::world(true,false);let world=state.viewer.as_mut().expect("viewer").interface.world.as_mut().expect("world");world.width=64_i64;world.height=128_i64;
    let projection=super::Projection::new(&state).expect("projection");let plot=projection.plot();assert_eq!(projection.tile_at(plot.x(),plot.y().saturating_add(4_i32)),Some(MapPoint::new(63_u16,2_u16)),"primitives_Scale16 no-filter floor(4*128/174)=2, not3; odd-row shifts must follow the actual sampled row");
}

/// Original palette row association, independently read rather than copied/guessed colors.
#[test]
fn radar_forest_uses_original_database_palette_not_main_map_fallback_rgb() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        let _scope=crate::gameplay::display::Scope::new((800_u32,600_u32));let root=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2");
        // Original Colors00 has ANSI comments; decode them without writing assets.
        let bytes=std::fs::read(root.join("ctp2_data/default/gamedata/Colors00.txt")).map_err(|error|error.to_string())?;let text=crate::gameplay::assets::text::decode(&bytes);
        let row=text.lines().filter_map(|line|{let mut words=line.split('#').next()?.split_whitespace();(words.next()==Some("COLORSET_COLOR")).then(||words.take(3_usize).map(str::parse::<u8>).collect::<Result<Vec<_>,_>>())}).nth(26_usize).ok_or("source forest row26")?.map_err(|error|error.to_string())?;
        let format=crate::gameplay::assets::tile::TileSet::load_from_installation(&root).map_err(|error|error.to_string())?.format;
        let expected=[expand5(row[0_usize]>>3_u8),if format==PixelFormat::Rgb565 {expand6(row[1_usize]>>2_u8)}else{expand5(row[1_usize]>>3_u8)},expand5(row[2_usize]>>3_u8)];
        let creator=canvas.texture_creator();let mut textures=GameplayTextures::load(&root,&creator,false).map_err(|error|error.to_string())?;
        let mut state=GameState::new(24_u16,18_u16,1_u8,9_u64);state.units.clear();state.cities.clear();state.selected_unit=None;state.selected_city=None;state.filters.radar_options.filter=false;
        for tile in &mut state.tiles {tile.fog=crate::gameplay::model::FogState::Visible;tile.terrain=crate::gameplay::model::TerrainKind::Forest;tile.art_base_type=Some(22_u8);}
        let mut camera=Camera::centered_on_selected(&state);camera.pan_pixels(100_000_i32,100_000_i32);
        crate::gameplay::runtime::render::radar::draw_chart(canvas,Some(&mut textures),&state,&camera,crate::gameplay::runtime::layout::radar_map_rect()).map_err(|error|error.to_string())?;
        let pixel=canvas.read_pixels(Some(sdl2::rect::Rect::new(99_i32,501_i32,1_u32,1_u32)),PixelFormatEnum::RGBA32)?;assert_eq!(&pixel[..3_usize],&expected,"database forest0 maps palette26 even though its art base is22; use neither fallback RGB nor art index as palette index");
        Ok(())
    });assert!(result.is_ok(),"original radar palette native pixels: {result:?}");
}
