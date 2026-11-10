//! Exact native retained HUD work/pixels; inert facts, no source files/services.
use super::ui;
use crate::gameplay::{display,model::{GameState,FogState,TerrainKind},runtime::{Camera,render,test_support::with_canvas,textures::GameplayTextures},ui_model::InGameUiModel};

/// Complete inert selected-source values; no fake services or artwork.
fn selected()->GameState {
    let mut state=GameState::new(16_u16,16_u16,1_u8,42_u64);state.popups.clear();state.units.truncate(1_usize);
    for tile in &mut state.tiles {tile.fog=FogState::Visible;}
    let id=crate::gameplay::model::UnitId::from_server_id("selected");state.units[0_usize].id=id;state.units[0_usize].kind=crate::gameplay::model::UnitKind::Warrior;state.units[0_usize].movement_points=200_i16;state.selected_unit=Some(id);
    state.viewer=Some(serde_json::from_value(serde_json::json!({"revision":7_i64,"turn":1_u32,"units":[{"id":"selected","type_id":"UNIT_WARRIOR","health":100_u8,"max_health":100_u8,"attack":1_u8,"defense":2_u8,"ranged":3_u8,"firepower":4_u8,"armor":5_u8}]})).expect("inert full own source"));state
}
/// Individual exact visible versus draw-irrelevant changes at the actual cache boundary.
fn change(case:u8,state:&mut GameState,view:&mut InGameUiModel) {
    match case {
        0_u8=>state.viewer.as_mut().expect("viewer").units[0_usize].facts["opaque_metadata"]=serde_json::json!([9_u8]),
        1_u8=>state.units[0_usize].movement_points=199_i16,
        2_u8=>state.units[0_usize].movement_points=100_i16,
        3_u8=>state.viewer.as_mut().expect("viewer").units[0_usize].facts["attack"]=serde_json::json!(7_u8),
        4_u8=>state.viewer.as_mut().expect("viewer").units[0_usize].facts["health"]=serde_json::json!(35_u8),
        5_u8=>state.viewer.as_mut().expect("viewer").units[0_usize].type_id="UNIT_ARCHER".to_owned(),
        6_u8=>state.gold=state.gold.saturating_add(10_i32),
        7_u8=>state.turn=state.turn.saturating_add(1_u32),
        8_u8=>state.units[0_usize].position=crate::gameplay::model::MapPoint::new(8_u16,8_u16),
        9_u8=>state.selected_unit=None,
        10_u8=>view.status_text="new exact visible footer".to_owned(),
        11_u8=>state.network=crate::gameplay::model::NetworkStatus::Pending,
        12_u8=>state.width=state.width.saturating_sub(1_u16),
        13_u8=>state.filters.grid= !state.filters.grid,
        14_u8=>view.sound_random=view.sound_random.wrapping_add(1_u32),
        _=>state.viewer.as_mut().expect("viewer").revision=8_i64,
    }
}

/// Received global pollution changes invalidate only when actual meter pixels differ.
#[test]
fn plain_hud_admits_public_pollution_changes_and_availability() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        let _screen=display::Scope::new((800_u32,600_u32));let creator=canvas.texture_creator();
        let mut textures=GameplayTextures::with_creator_for_test(&creator);let mut state=selected();let view=InGameUiModel::default();let camera=Camera::centered_on_selected(&state);let mut paints=0_usize;
        for (level,status,expected) in [(0_i64,"available",1_usize),(50_i64,"available",2_usize),(51_i64,"available",2_usize),(51_i64,"disabled",3_usize),(51_i64,"unavailable",4_usize)] {
            let viewer=state.viewer.as_mut().expect("viewer");
            viewer.interface.rules=Some(serde_json::json!({"content_hash":"pin"}).into());
            viewer.interface.global_pollution=Some(serde_json::from_value(serde_json::json!({"version":"ctp2-public-global-pollution-v1","revision":7_i64,"turn":1_u32,"rules_hash":"pin","status":status,"level":level,"next_trigger":100_i64})).expect("received public aggregate"));
            ui(canvas,&mut textures,&state,&view,&camera,None.into(),|target,textures| {paints=paints.saturating_add(1_usize);render::radar::draw_radar(target,textures,&state,&camera)}).map_err(|error|error.to_string())?;
            assert_eq!(paints,expected,"actual retained pollution admission {level}/{status}");
        }
        Ok(())
    });assert!(result.is_ok(),"pollution HUD repaint: {result:?}");
}

/// Neither hidden map detail nor closed-manager/command/audio bookkeeping is HUD paint.
#[test]
fn plain_hud_reuses_pixels_after_unrelated_same_revision_model_and_ui_updates() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        let _screen=display::Scope::new((800_u32,600_u32));let creator=canvas.texture_creator();let mut textures=GameplayTextures::with_creator_for_test(&creator);
        let mut state=GameState::new(64_u16,48_u16,1_u8,42_u64);state.popups.clear();let camera=Camera::centered_on_selected(&state);let mut view=InGameUiModel::default();let mut paints=0_usize;
        for step in 0_u8..4_u8 {
            if step==1_u8 {state.tiles[0_usize].fog=FogState::Hidden;state.tiles[0_usize].terrain=TerrainKind::Water;state.tiles[0_usize].river= !state.tiles[0_usize].river;}
            if step==2_u8 {view.sound_random=view.sound_random.wrapping_add(1_u32);}
            if step==3_u8 {state.units[0_usize].vision_radius=state.units[0_usize].vision_radius.saturating_add(1_i16);}
            ui(canvas,&mut textures,&state,&view,&camera,None.into(),|target,textures| {paints=paints.saturating_add(1_usize);render::radar::draw_radar(target,textures,&state,&camera)}).map_err(|error|error.to_string())?;
        }
        assert_eq!(paints,1_usize,"actual unchanged ordinary HUD pixels must not repaint for map-only/inaudible bookkeeping/vision metadata");Ok(())
    });assert!(result.is_ok(),"plain HUD scoped dependencies: {result:?}");
}

/// Visible terrain changes affect the chart, not the original panel/menu controls.
#[test]
fn plain_hud_color_only_damage_repairs_radar_without_repainting_panel_or_menu() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        let _screen=display::Scope::new((800_u32,600_u32));let creator=canvas.texture_creator();let mut textures=GameplayTextures::with_creator_for_test(&creator);
        let mut state=GameState::new(16_u16,16_u16,1_u8,42_u64);state.popups.clear();let camera=Camera::centered_on_selected(&state);let view=InGameUiModel::default();let mut paints=0_usize;
        for step in 0_u8..3_u8 {
            if step==1_u8 {for tile in &mut state.tiles {tile.fog=FogState::Visible;tile.terrain=TerrainKind::Desert;}}
            ui(canvas,&mut textures,&state,&view,&camera,None.into(),|target,textures| {paints=paints.saturating_add(1_usize);render::radar::draw_radar(target,textures,&state,&camera)}).map_err(|error|error.to_string())?;
        }
        assert_eq!(paints,1_usize,"changed sampled terrain repairs the chart only; unchanged panel/menu never repaint");Ok(())
    });assert!(result.is_ok(),"chart-only HUD damage: {result:?}");
}

/// Same-revision actual labels/health/controls still invalidate; identical values do not.
#[test]
fn exact_plain_hud_dependency_matrix_preserves_relevant_updates_without_metadata_paints() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        let _screen=display::Scope::new((800_u32,600_u32));let creator=canvas.texture_creator();
        for case in 0_u8..16_u8 {
            let mut textures=GameplayTextures::with_creator_for_test(&creator);let mut state=selected();let mut view=InGameUiModel::default();let camera=Camera::centered_on_selected(&state);let mut paints=0_usize;
            for frame in 0_u8..3_u8 {
                if frame==1_u8 {change(case,&mut state,&mut view);}
                ui(canvas,&mut textures,&state,&view,&camera,None.into(),|target,textures| {paints=paints.saturating_add(1_usize);render::radar::draw_radar(target,textures,&state,&camera)}).map_err(|error|error.to_string())?;
                assert!(matches!(textures.retained.ui.as_ref().map(|key|&key.content),Some(&super::UiContent::Plain(_))),"ordinary key must contain draw-only inputs, never a partial/full cloned canonical DTO");
            }
            let expected=if (2_u8..=7_u8).contains(&case)||(9_u8..=11_u8).contains(&case) {2_usize}else{1_usize};
            assert_eq!(paints,expected,"exact source dependency case{case}");
        }Ok(())
    });assert!(result.is_ok(),"actual HUD dependency matrix: {result:?}");
}

/// Full source-style glyph pixels/terminal state are the oracle, not normalized keys.
#[test]
fn plain_hud_chart_repairs_and_draw_only_inputs_match_complete_cold_frames_at_native_density() {
    let result=with_canvas((1600_u32,1200_u32),|canvas| {
        let _screen=display::Scope::new((1600_u32,1200_u32));let creator=canvas.texture_creator();
        let context=sdl2::ttf::init().map_err(|error|error.to_string())?;let source=crate::gameplay::ui_model::management::typography::SourceFont::default();
        let (path,_exact)=crate::gameplay::runtime::fonts::discovery::find(None,&source).ok_or("system test font unavailable")?;let font=crate::gameplay::runtime::fonts::Font::load(&context,&path,10_u16)?;
        for percent in [100_u16,175_u16,200_u16] {
            for case in 0_u8..26_u8 {
                let mut cached=GameplayTextures::with_creator_for_test(&creator);let mut cold=GameplayTextures::with_creator_for_test(&creator);let mut state=selected();let mut view=InGameUiModel::default();view.management.ui_scale=crate::config::ctp2_options::ui_scale::UiScale::from_percent(percent).ok_or("source scale")?;
                if case==25_u8 {state.filters.radar_options.units=false;}
                let mut camera=Camera::centered_on_selected(&state);let input=crate::gameplay::runtime::MovementInputState::default();
                for frame in 0_u8..if case==24_u8 {3_u8}else{2_u8} {
                    if frame==1_u8||(case==24_u8&&frame==2_u8) {match case {
                        16_u8=>{for tile in &mut state.tiles {tile.terrain=TerrainKind::Desert;tile.fog=FogState::Visible;}},
                        17_u8=>{camera.pan_pixels(17_i32,23_i32);state.units[0_usize].position=crate::gameplay::model::MapPoint::new(8_u16,8_u16);},
                        18_u8=>state.filters.radar_options.units= !state.filters.radar_options.units,
                        19_u8=>state.filters.radar_options.cities= !state.filters.radar_options.cities,
                        20_u8=>state.filters.radar_options.borders= !state.filters.radar_options.borders,
                        21_u8=>state.filters.radar_options.filter= !state.filters.radar_options.filter,
                        22_u8=>state.filters.radar_options.trade= !state.filters.radar_options.trade,
                        23_u8=>state.filters.radar_options.terrain= !state.filters.radar_options.terrain,
                        24_u8=>state.filters.radar_options.minimized= !state.filters.radar_options.minimized,
                        25_u8=>view.radar_pressed=Some(crate::gameplay::model::radar::RadarOption::Units),
                        _=>change(case,&mut state,&mut view),
                    }}
                    render::draw_frame(canvas,&mut cached,&state,&view,&camera,&input,Some(&font)).map_err(|error|error.to_string())?;
                    let actual=canvas.read_pixels(None,sdl2::pixels::PixelFormatEnum::RGBA32)?;let terminal=(canvas.draw_color(),canvas.blend_mode(),canvas.clip_rect(),canvas.scale());
                    cold.retained=super::Layers::default();cold.ui_layer=None;cold.radar=crate::gameplay::runtime::textures::radar::TerrainCache::default();
                    render::draw_frame(canvas,&mut cold,&state,&view,&camera,&input,Some(&font)).map_err(|error|error.to_string())?;
                    let expected=canvas.read_pixels(None,sdl2::pixels::PixelFormatEnum::RGBA32)?;
                    assert_eq!(actual.iter().zip(&expected).position(|(left,right)|left!=right),None,"ALL native pixels source scale{percent} case{case} frame{frame}");
                    assert_eq!(terminal,(canvas.draw_color(),canvas.blend_mode(),canvas.clip_rect(),canvas.scale()),"original terminal SDL state scale{percent} case{case} frame{frame}");
                }
            }
        }Ok(())
    });assert!(result.is_ok(),"complete exact HUD source glyph/plot/density proof: {result:?}");
}

/// Lost/returned public chart geometry clears old pixels rather than keeping a stale map.
#[test]
fn plain_hud_chart_domain_disappearance_and_return_match_uncached_source_pixels() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        let _screen=display::Scope::new((800_u32,600_u32));let creator=canvas.texture_creator();let mut textures=GameplayTextures::with_creator_for_test(&creator);let mut state=selected();let view=InGameUiModel::default();let camera=Camera::centered_on_selected(&state);let plot=crate::gameplay::runtime::layout::radar_map_rect();
        for width in [16_u16,0_u16,16_u16] {
            state.width=width;
            ui(canvas,&mut textures,&state,&view,&camera,None.into(),|target,textures|render::radar::draw_radar(target,textures,&state,&camera)).map_err(|error|error.to_string())?;
            let actual=canvas.read_pixels(Some(plot),sdl2::pixels::PixelFormatEnum::RGBA32)?;let terminal=(canvas.draw_color(),canvas.blend_mode());
            render::radar::draw_chart(canvas,None,&state,&camera,plot).map_err(|error|error.to_string())?;
            let expected=canvas.read_pixels(Some(plot),sdl2::pixels::PixelFormatEnum::RGBA32)?;
            assert_eq!(actual.iter().zip(&expected).position(|(left,right)|left!=right),None,"entire original chart interior must clear/restore exactly at width{width}");
            canvas.set_draw_color(terminal.0);canvas.set_blend_mode(terminal.1);
        }Ok(())
    });assert!(result.is_ok(),"lost/restored chart lifecycle: {result:?}");
}

/// Failed full paint and unproved scopes never publish optimistic warm keys.
#[test]
fn plain_hud_failure_retries_and_exceptional_consumers_keep_full_value_guards() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        let _screen=display::Scope::new((800_u32,600_u32));let creator=canvas.texture_creator();let mut textures=GameplayTextures::with_creator_for_test(&creator);let mut state=selected();let mut view=InGameUiModel::default();let camera=Camera::centered_on_selected(&state);let mut paints=0_usize;
        for phase in 0_u8..5_u8 {
            if phase==1_u8 {view.active_tab=crate::gameplay::ui_model::ControlPanelTab::Domestic;}
            if phase==2_u8 {state.units[0_usize].vision_radius=99_i16;}
            if phase==3_u8 {view.active_tab=crate::gameplay::ui_model::ControlPanelTab::Unit;}
            let result=ui(canvas,&mut textures,&state,&view,&camera,None.into(),|_,_| {paints=paints.saturating_add(1_usize);if phase==3_u8 {Err(crate::gameplay::runtime_error("injected native HUD paint failure".to_owned()))}else{Ok(())}});
            if phase==3_u8 {assert!(result.is_err()&&textures.retained.ui.is_none(),"failed transition cannot publish partly painted source pixels");}else{result.map_err(|error|error.to_string())?;}
        }
        assert_eq!(paints,5_usize,"exceptional tab still sees full model changes; failed ordinary paint retries instead of reusing partial pixels");Ok(())
    });assert!(result.is_ok(),"conservative scope and error lifecycle: {result:?}");
}
