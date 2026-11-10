//! Exact ordinary-HUD painter dependencies; never a fabricated canonical model.
use alloc::sync::Arc;
use super::{panel,menus};
use crate::gameplay::{GameplayError,assets::layout::LayoutNode,model::{GameState,NetworkStatus,UnitId},runtime::textures::GameplayTextures,ui_model::{InGameUiModel,ControlPanelTab,MenuRect,management::ManagerWidget}};
use sdl2::pixels::Color;

/* Released ctp2_source/ctp2_code/ui/interface/UnitControlPanel.cpp::Update ->
 * UpdateSingleSelectionDisplay/UpdateTransportSelectionDisplay/UpdateOrderButtons;
 * UnitControlPanel (constructor) binds these controls and SetSelectionMode;
 * SelectedUnit -> SetSelectionMode -> Update, and installed english/uidata/
 * layouts/controlpanel.ldl::ControlPanelWindow.ControlPanel.ControlTabPanel.
 * UnitTab.TabPanel.UnitSelectionDisplay.{SingleSelect,TransportSelect,
 * UnitSelect.Label} establish the existing portrait, numeric
 * faces, health/cargo/stack and twelve order cells. Share actual title/number/
 * art-enable helpers with that unchanged painter, not a revision/DTO subset.
 * TurnYearStatus.cpp::Update/DrawDougsProgress -> TurnYearStatus/DougsProgressBar;
 * DomesticControlPanel.cpp::UpdateGoldPW -> MainMenu.GoldStatic/PWStatic;
 * InfoBar.cpp::SetTextFromMap + StatusBar.cpp::SetText -> ControlPanel.StatusBar;
 * ctp2_menubar.cpp::DrawThis -> controlpanel.ldl::MainMenu preserve existing
 * labels/colors/bounds/source art. Public actor color, unavailable balances,
 * map herald and server-granted orders remain explicit existing integration
 * differences, not original-source gameplay inference. Fix no input/geometry/
 * density here: current full facts/quotes still serve input and reconciliation.
 * Only the ordinary unexpanded Unit HUD is proved; opaque/modal/other-tab/
 * expanded consumers keep conservative exact model/UI equality until audited.
 */
/// Same complete visible ordinary HUD, excluding independent chart/outline pixels.
#[derive(PartialEq,Eq)]
pub(in crate::gameplay::runtime) struct Plain {
    /// Existing source menu labels/positions; categories are input-only when closed.
    buttons:Vec<(&'static str,i32,u32)>,
    /// Exact available own PW/gold labels, including unknown versus known zero.
    balances:(Option<i32>,Option<i32>),
    /// Admitted pollution pixels/availability, not unrelated observation metadata.
    pollution:menus::PollutionMeter,
    /// Actual calendar string, not unrelated turn/receipt bookkeeping.
    date:String,
    /// Source optional progress-bar draw and actual current palette RGB.
    progress:Option<Color>,
    /// Only unread existence changes the inactive Messages tab's color.
    unread:bool,
    /// Immutable exact numeric-control styles, source inheritance/lookup and cargo definitions.
    panel:Arc<LayoutNode>,
    /// None is the actually empty selection, not a made-up blank unit.
    unit:Option<Unit>,
    /// Cargo changes which original panel body is painted.
    cargo:bool,
    /// Original runtime cargo widgets normalized to draw-only fields.
    transport:Vec<Widget>,
    /// Actual twelve art/enabled decisions; command payloads/revisions are not pixels.
    orders:Vec<(Option<&'static str>,bool)>,
    /// Original radar visibility.
    radar:bool,
    /// Actual source switch imagery/window position, independently of map colors.
    radar_options:crate::gameplay::model::radar::RadarPreferences,
    /// Source press feedback changes images without changing any preference.
    radar_pressed:Option<crate::gameplay::model::radar::RadarOption>,
    /// Exact existing unavailable/pending/resynchronizing top-center banner.
    network:NetworkStatus,
    /// Actual permission-safe tip string, including pointer/focus-control text.
    footer:String,
}
/// Actual selected title and optional single-selection body (cargo hides the latter).
#[derive(PartialEq,Eq)]
struct Unit {
    /// Exact resolved/localized/unknown-art-independent label.
    title:String,
    /// None when the source transport body replaces single selection.
    single:Option<Single>,
}
/// Existing native single-selection values, without unrelated unit facts/actions.
#[derive(PartialEq,Eq)]
struct Single {
    /// Exact currently resolvable large original portrait name.
    portrait:Option<String>,
    /// Six labels shared with actual painting, including integer movement rounding.
    values:[String;6_usize],
    /// Exact existing96px fractional bar and received availability/preview fallback.
    health:Option<(u32,(u8,u8,u8))>,
    /// Current co-located living count, not all world actors.
    count:usize,
    /// Same source player palette used for the portrait's existing herald.
    color:Color,
}
/// Descriptor fields actually read by the management widget/layer/label/source-switch painters.
#[derive(PartialEq,Eq)]
struct Widget {
    /// Existing row-outline/special-close-art dispatch, never an opaque input ID.
    class:WidgetClass,
    /// Actual localized/received visible text.
    label:String,
    /// Original exact authored/resolved placement.
    rect:MenuRect,
    /// Actual style/art/primitive/text; two explicitly unused transport identity labels are input-only.
    node:LayoutNode,
    /// Painter reads only availability, not the immutable current command/quote body.
    enabled:bool,
    /// Disabled foreground/shadow uses presence, not the reason's opaque metadata.
    unavailable:bool,
    /// Actual source switch/row state.
    selected:bool,
}
/// Mutually exclusive source identity classes actually used by the widget painter.
#[derive(PartialEq,Eq)]
enum WidgetClass {
    /// Slash-marked selected rows get the original row outline.
    Row,
    /// Exact existing close-control art fallback.
    PopupClose,
    /// Remaining identities have no special ID-driven paint behavior.
    Ordinary,
}
impl From<ManagerWidget> for Widget {
    fn from(value:ManagerWidget)->Self {
        /* ui_model/transport/panel.rs::set_icon attaches transport-unit-id/name
         * as modern identity/accessibility metadata, not original LDL styling.
         * render/management::{draw_widget,layered_image} and its layers/labels/
         * source_switch painters read neither field. Normalize ONLY this detached
         * visual descriptor, never the current widget, source layout or canonical
         * facts/quotes. Original SingleSelect/TransportSelect art and callbacks
         * remain as cited above; actual input always constructs current widgets.
         */
        let mut node=value.node;node.fields.retain(|key,_value|!matches!(key.as_str(),"transport-unit-id"|"transport-unit-name"));
        let class=if value.id.contains('/') {WidgetClass::Row}else if value.id=="PopupClose" {WidgetClass::PopupClose}else{WidgetClass::Ordinary};
        Self {class,label:value.label,rect:value.rect,node,enabled:value.intent.is_some(),unavailable:value.unavailable.is_some(),selected:value.selected}
    }
}
impl Plain {
    /// Only prove the known ordinary painter; exceptional consumers stay conservative.
    pub(in crate::gameplay::runtime) fn capture(textures:&mut GameplayTextures<'_>,state:&GameState,ui:&InGameUiModel)->Result<Option<Self>,GameplayError> {
        if !ordinary(state,ui) {return Ok(None);}
        let cargo=crate::gameplay::ui_model::transport::visible(state,ui);
        let unit=state.selected_unit().map(|selected| {
            let art=textures.unit_art(state,selected)?;
            let source=state.viewer.as_ref().and_then(|viewer|viewer.units.iter().find(|source|UnitId::from_server_id(&source.id)==selected.id));
            let single=(!cargo).then(||Single {
                portrait:art.as_ref().map(|art|art.portrait.clone()),
                values:panel::unit_values(source,selected.movement_points),
                health:crate::gameplay::ui_model::stack::health_bar(source,96_u32).or_else(||(!state.authoritative).then_some((96_u32,(0_u8,255_u8,0_u8)))),
                count:state.units.iter().filter(|candidate|candidate.alive&&candidate.position==selected.position).count(),
                color:textures.player_color(state,&selected.owner,false),
            });
            Ok(Unit {title:panel::unit_title(art,source,selected.kind,ui),single})
        }).transpose()?;
        Ok(Some(Self {buttons:ui.menu_buttons.iter().map(|button|(button.label,button.x,button.width)).collect(),balances:menus::balances(state),pollution:menus::pollution(state),date:crate::gameplay::ui_model::observed::date(state),progress:panel::progress_color(textures,state),unread:ui.messages.unread()>0_usize,panel:Arc::clone(&ui.management.panel),unit,cargo,transport:crate::gameplay::ui_model::transport::widgets(state,ui).into_iter().map(Widget::from).collect(),orders:panel::order_icons(state),radar:state.filters.radar,radar_options:state.filters.radar_options,radar_pressed:ui.radar_pressed.filter(|option|!state.filters.radar_options.enabled(*option)),network:state.network,footer:ui.footer_status(state).into_owned()}))
    }
}
/// Input/body/reason normalization remains independent of current semantic authority.
#[cfg(test)]
mod tests;

/// Exact scope of this independent panel/menu/chart proof; no hidden fallback guesses.
fn ordinary(state:&GameState,ui:&InGameUiModel)->bool {
    let extent=crate::gameplay::display::size();
    extent.0>=800_u32&&extent.1>=600_u32&&state.popups.is_empty()&&ui.active_tab==ControlPanelTab::Unit&&!ui.stack_expanded&&ui.management.view.is_none()&&ui.open_menu.is_none()&&ui.context.is_none()&&ui.map_info.is_none()&&ui.great_library.is_none()&&ui.operation.is_none()&&ui.battle.is_none()&&ui.messages.selected.is_none()
}
