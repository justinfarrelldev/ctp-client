//! Full-window native gameplay layout; no captures, asset copies or live services.
use super::{Camera, MovementInputState, layout, responsive};
use crate::gameplay::{display, model::GameState, ui_model::{InGameUiModel, ControlPanelTab, management::{ManagementUi,ManagerKind}}, assets::layout::LayoutBook};
use std::path::Path;

#[test]
fn responsive_gameplay_anchors_and_semantic_panel_controls_follow_actual_extent() {
    let initial=display::size();
    let state=GameState::new(24_u16,18_u16,1_u8,42_u64);
    for extent in [(1280_u32,720_u32),(1920_u32,1080_u32),(2560_u32,1080_u32),(1280_u32,1024_u32)] {
        let _scope=display::Scope::new(extent);
        let (width,height)=display::signed();
        assert_eq!(layout::panel_origin(),(width.saturating_sub(601_i32),height.saturating_sub(184_i32)),"unchanged native panel is fully bottom-right");
        assert_eq!(layout::radar_rect().y(),height.saturating_sub(222_i32),"source single-row radar fully bottom-left");
        let end=layout::end_turn_button_rect();
        assert_eq!(end.x.saturating_add(i32::try_from(end.width).expect("native width")),width,"native and accessible end-turn reach right edge");
        assert!(layout::click_in_non_map_ui(&state,end.x,end.y),"anchored button cannot fall through into movement");
        assert!(!layout::click_in_non_map_ui(&state,500_i32,300_i32),"expanded middle map remains interactive");
        assert_eq!(super::cursor::edge_direction(Some((width.saturating_sub(1_i32),300_i32))),Some(super::cursor::CursorKind::ScrollRight),"scroll edge follows full window");
        let mut camera=Camera::centered_on_selected(&state);
        let selected=state.selected_unit().expect("unit").position;
        camera.center_on(selected);
        let pick=camera.tile_click_center_to_screen(selected);
        assert_eq!(camera.screen_to_tile(pick.0,pick.1),Some(selected),"full-window camera round trip retains canonical tile");
    }
    assert_eq!(display::size(),initial,"main menu/default fixture extent restored");
}

#[test]
fn responsive_resize_preserves_camera_selection_and_cancels_coordinate_capture() {
    let mut scope=display::Scope::new((800_u32,600_u32));
    let state=GameState::new(24_u16,18_u16,1_u8,42_u64); let before=state.clone();
    let mut ui=InGameUiModel {pointer:Some((600_i32,500_i32)),..InGameUiModel::default()};
    let mut camera=Camera::centered_on_selected(&state); let mut movement=MovementInputState::default();
    responsive::reflow(&mut scope,(1920_u32,1080_u32),&state,&mut ui,&mut camera,&mut movement);
    assert_eq!(ui.pointer,None,"stale native coordinates do not target moved controls");
    assert_eq!(state,before,"resize is never gameplay execution");
    let selected=state.selected_unit().expect("selected").position;
    assert_eq!(camera.tile_click_center_to_screen(selected),(960_i32,540_i32),"resize preserves current world center, not a new selection/zoom");
    let stable=camera;
    responsive::reflow(&mut scope,(1921_u32,1081_u32),&state,&mut ui,&mut camera,&mut movement);
    responsive::reflow(&mut scope,(1920_u32,1080_u32),&state,&mut ui,&mut camera,&mut movement);
    assert_eq!(camera,stable,"odd-pixel resize round trips cannot accumulate camera drift or unit jumps");
}

#[test]
fn responsive_source_managers_and_ruin_messages_move_without_enlarging_controls() {
    let root=Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2");
    let state=GameState::new(24_u16,18_u16,1_u8,42_u64);
    let mut ui=InGameUiModel {management:ManagementUi::new(LayoutBook::load(&root).expect("read-only LDL")).expect("cached UI"),..InGameUiModel::default()};
    let mut scope=display::Scope::new((800_u32,600_u32));
    ui.management.open(ManagerKind::Sound,&state,None);
    let old=ui.management.widgets(&state).into_iter().find(|widget|widget.id=="SFXSlider").expect("source slider").rect;
    scope.resize((1920_u32,1080_u32));
    let current=ui.management.widgets(&state).into_iter().find(|widget|widget.id=="SFXSlider").expect("same source slider").rect;
    assert_eq!((current.width,current.height),(old.width,old.height),"dialog control is native-sized, not a scaled800x600 image");
    assert!(current.x>old.x&&current.y>old.y,"source centered dialog follows current extent");
    let log=&mut ui.messages;
    log.items.push(crate::gameplay::server::v2::Notification {id:"ruin".to_owned(),kind:"ruin.explored".to_owned(),..crate::gameplay::server::v2::Notification::default()});
    log.open("ruin");
    let message=log.window();
    assert_eq!((message.x,message.y,message.width,message.height),(1485_i32,80_i32,380_u32,185_u32),"ruin message keeps native dimensions and original top/right margins");
    assert!(message.y.saturating_add(i32::try_from(message.height).expect("height"))<layout::panel_origin().1,"ruin message stays above bottom HUD");
}

#[test]
fn responsive_resize_moves_cached_confirmation_without_rebasing_its_command() {
    let viewer:crate::gameplay::server::ServerProjection=serde_json::from_value(serde_json::json!({"revision":7_i64,"turn":1_u32,"tiles":[{"id":"a","x":1_u16,"y":1_u16,"terrain":"TERRAIN_PLAINS"}],"units":[{"id":"u","owner_id":"human","tile_id":"a","type_id":"UNIT_WARRIOR"}],"legal_actions":[{"route":"fortify","entity_id":"u","payload":{"unit_id":"u"}}]})).expect("current action");
    let state=GameState::from_server_projection(&viewer,1_u8,1_u64);
    let mut scope=display::Scope::new((800_u32,600_u32));
    let mut dialog=crate::gameplay::ui_model::operations::OperationDialog::actions(&state,"Confirm",viewer.interface.legal_actions.iter().cloned()).expect("captured command");
    let command=dialog.choices[0_usize].command.clone();
    let rect=crate::gameplay::ui_model::MenuRect {x:330_i32,y:330_i32,width:70_u32,height:24_u32};
    dialog.confirmation.push(crate::gameplay::ui_model::management::ManagerWidget {id:"LeftButton".to_owned(),label:"OK".to_owned(),rect,node:crate::gameplay::assets::layout::LayoutNode::default(),intent:Some(crate::gameplay::ui_model::management::ManagerIntent::Submit(command.clone())),unavailable:None,selected:false});
    let mut ui=InGameUiModel {operation:Some(dialog),..InGameUiModel::default()};
    responsive::reflow(&mut scope,(1920_u32,1080_u32),&state,&mut ui,&mut Camera::for_test_identity(),&mut MovementInputState::default());
    let current=ui.operation.as_ref().expect("same modal");
    assert_eq!(current.confirmation[0_usize].rect.x,890_i32,"cached button moves with window center");
    assert_eq!(current.confirmation[0_usize].rect.y,570_i32,"native modal control remains clickable");
    assert_eq!(current.choices[0_usize].command,command,"resize must not approve or rebase a captured operation");
}

#[test]
fn responsive_native_panel_radar_and_menu_pixels_are_not_upscaled_on_widescreen() {
    let result=super::test_support::with_canvas((1920_u32,1080_u32),|canvas| {
        let root=Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2");
        let creator=canvas.texture_creator();
        let mut textures=super::textures::GameplayTextures::load(&root,&creator,true).map_err(|error|error.to_string())?;
        let viewer:crate::gameplay::server::ServerProjection=serde_json::from_value(serde_json::json!({"revision":1_i64,"turn":1_u32,"tiles":[],"units":[],"cities":[]})).map_err(|error|error.to_string())?;
        let mut state=GameState::from_server_projection(&viewer,1_u8,1_u64); state.popups.clear();
        let ui=InGameUiModel {active_tab:ControlPanelTab::Unit,..InGameUiModel::default()};
        let camera=Camera::for_test_identity(); let input=MovementInputState::default();
        let mut scope=display::Scope::new((800_u32,600_u32));
        let mut target=super::frame::new_target(&creator,canvas).map_err(|error|error.to_string())?;
        super::render::draw_frame(canvas,&mut textures,&state,&ui,&camera,&input,None).map_err(|error|error.to_string())?;
        let reference=canvas.read_pixels(None,sdl2::pixels::PixelFormatEnum::RGBA32)?;
        scope.resize((1920_u32,1080_u32));
        super::frame::refresh_target(&creator,&mut target,canvas).map_err(|error|error.to_string())?;
        if (target.query().width,target.query().height)!=(1920_u32,1080_u32) {return Err("resized framebuffer is still an800x600 texture".to_owned());}
        super::render::draw_frame(canvas,&mut textures,&state,&ui,&camera,&input,None).map_err(|error|error.to_string())?;
        let wide=canvas.read_pixels(None,sdl2::pixels::PixelFormatEnum::RGBA32)?;
        for (x,y,width,height,dx,dy) in [(199_usize,416_usize,601_usize,184_usize,1120_usize,480_usize),(0_usize,378_usize,198_usize,36_usize,0_usize,480_usize),(0_usize,414_usize,12_usize,174_usize,0_usize,480_usize),(186_usize,414_usize,12_usize,174_usize,0_usize,480_usize),(0_usize,588_usize,198_usize,12_usize,0_usize,480_usize),(0_usize,0_usize,480_usize,24_usize,0_usize,0_usize),(480_usize,0_usize,320_usize,24_usize,1120_usize,0_usize)] {
            for row in 0_usize..height {for column in 0_usize..width {
                let old=y.saturating_add(row).saturating_mul(1920_usize).saturating_add(x.saturating_add(column)).saturating_mul(4_usize);
                let new=y.saturating_add(dy).saturating_add(row).saturating_mul(1920_usize).saturating_add(x.saturating_add(dx).saturating_add(column)).saturating_mul(4_usize);
                if reference[old..old.saturating_add(4_usize)]!=wide[new..new.saturating_add(4_usize)] {return Err(format!("native region mismatch at {x},{y}+{column},{row}"));}
            }}
        }
        let gap=10_usize.saturating_mul(1920_usize).saturating_add(1000_usize).saturating_mul(4_usize);
        if wide[gap..gap.saturating_add(3_usize)]==[0_u8,0_u8,0_u8] {return Err("original UPTB00 grey gap was left black".to_owned());}
        let mut terrain=GameState::new(100_u16,100_u16,1_u8,42_u64); terrain.popups.clear(); terrain.units.clear(); terrain.cities.clear(); terrain.selected_unit=None;
        for tile in &mut terrain.tiles {tile.fog=crate::gameplay::model::FogState::Visible;tile.terrain=crate::gameplay::model::TerrainKind::Grassland;tile.feature=None;}
        let mut map_camera=Camera::for_test_identity();map_camera.center_on(crate::gameplay::model::MapPoint::new(50_u16,50_u16));
        super::render::draw_frame(canvas,&mut textures,&terrain,&ui,&map_camera,&input,None).map_err(|error|error.to_string())?;
        let full=canvas.read_pixels(None,sdl2::pixels::PixelFormatEnum::RGBA32)?;
        for x in [1_usize,1918_usize] {
            let index=300_usize.saturating_mul(1920_usize).saturating_add(x).saturating_mul(4_usize);
            if full[index..index.saturating_add(3_usize)]==[0_u8,0_u8,0_u8] {return Err(format!("known map still clipped to a pillarbox at x{x}"));}
        }
        Ok(())
    });
    assert!(result.is_ok(),"native full-window original-art rendering: {result:?}");
}
