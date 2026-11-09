//! Released Battle View presentation inputs, never game-state/combat authority.
use super::{MenuRect,management::{ManagerIntent,ManagerWidget}};
use crate::gameplay::{GameplayError,asset_error,assets::layout::{LayoutBook,LayoutNode}};
use alloc::collections::{BTreeMap,BTreeSet};
use std::time::Instant;

/// Original side, controlling facing and formation projection, not diplomacy.
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Side {
    /// Attacking formation faces original direction1.
    Attacker,
    /// Defending formation faces original direction5.
    Defender,
}
/// Presentation action explicitly supplied by a fixture or authorized event.
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Action {
    /// Original idle action (move fallback only if idle is missing).
    Idle,
    /// Actual original attack action; no locally inferred damage.
    Attack,
    /// Explicit authorized/mock death, not inferred from HP, disappearance or totals.
    Death,
}
/// One permitted actor appearance/placement. This is NOT a server wire schema.
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Participant {
    /// Presentation identity, not permission to select a foreign canonical unit.
    pub token:String,
    /// Explicit side from the admitted presentation.
    pub side:Side,
    /// Source tactical depth0..3, not an on-map coordinate.
    pub column:u8,
    /// Source lane0..6, with center3.
    pub row:u8,
    /// Original installed sprite-group ID.
    pub sprite:u16,
    /// Exact permitted unit-definition key for its original sound catalog.
    pub unit_type:String,
    /// Explicit presentation event identity; frames do not create new sound events.
    pub event:u64,
    /// Explicit event action; no outcome is derived from the animation.
    pub action:Action,
    /// Time inside this presentation action, independent of render frequency.
    pub elapsed_ms:u64,
    /// Permitted HP ratio in thousandths; absent means private/unknown.
    pub health:Option<u16>,
}
/* Released ui/interface/battleview.cpp::GetAttackerPos/GetDefenderPos and
 * battleview.h facings1/5 establish these diagonal anchors; Actor.h adds48/48
 * later during sprite drawing. CTP2Combat.h uses4x7 tactical slots, while
 * battleview.h has12 actors per side. Inputs must be explicitly supplied: never
 * sort/count hidden defenders or infer placement from aggregate casualties.
 */
impl Participant {
    /// Exact source actor anchor relative to `BattleViewArea`, before SPR hotspot.
    #[must_use]
    pub fn position(&self)->(i32,i32) {
        let row=i32::from(self.row);let column=i32::from(self.column);
        match self.side {
            Side::Attacker=>(105_i32.saturating_add(row.saturating_mul(58_i32)).saturating_sub(column.saturating_mul(58_i32)),75_i32.saturating_add(row.saturating_mul(34_i32)).saturating_add(column.saturating_mul(34_i32))),
            Side::Defender=>(163_i32.saturating_add(row.saturating_mul(58_i32)).saturating_add(column.saturating_mul(58_i32)),41_i32.saturating_add(row.saturating_mul(34_i32)).saturating_sub(column.saturating_mul(34_i32))),
        }
    }
}
/// A read-only presentation frame, not a simulation or current public server DTO.
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Frame {
    /// Viewer-authorized plural attacking civilization name.
    pub attackers:String,
    /// Viewer-authorized plural defending civilization name.
    pub defenders:String,
    /// Original public palette slot for the attacking flag/herald.
    pub attacker_color:u8,
    /// Original public palette slot for the defending flag/herald.
    pub defender_color:u8,
    /// Original terrain-table index, not a guessed background filename.
    pub terrain:u8,
    /// Explicit original sea-origin/land-target split-scene choice.
    pub split:bool,
    /// Optional authorized city appearance; no private building inference.
    pub city:Option<String>,
    /// Terrain percent, city additive bonus, fort percent, fortified percent.
    pub bonuses:[Option<i32>;4_usize],
    /// Explicit permitted participant records; no derived private roster.
    pub actors:Vec<Participant>,
}
impl Frame {
    /// Bounds source arrays/coordinates and rejects ambiguous presentation records.
    ///
    /// # Errors
    /// Rejects invalid slots, duplicate tokens/slots, private-HP overflow or >12/side.
    pub fn validate(&self)->Result<(),GameplayError> {
        let mut tokens=BTreeSet::new();let mut positions=BTreeSet::new();let mut counts=[0_u8;2_usize];
        for actor in &self.actors {
            let side=usize::from(actor.side==Side::Defender);
            counts[side]=counts[side].saturating_add(1_u8);
            if actor.token.is_empty()||actor.token.len()>128_usize||actor.token.chars().any(char::is_control)||!tokens.insert(actor.token.as_str())||!positions.insert((side,actor.column,actor.row))||actor.column>=4_u8||actor.row>=7_u8||actor.health.is_some_and(|hp|hp>1000_u16)||counts[side]>12_u8 {return Err(asset_error("invalid battle presentation record".to_owned()));}
        }
        if self.attacker_color>16_u8||self.defender_color>16_u8||self.actors.iter().any(|actor|actor.unit_type.is_empty()||actor.unit_type.len()>128_usize||actor.unit_type.chars().any(char::is_control))||self.terrain>=26_u8 {return Err(asset_error("unknown battle terrain table index".to_owned()));}Ok(())
    }
}
/// Cached installed window nodes and art-intrinsic dimensions, shared by input/paint.
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Layout {
    /// Resolved original root; participants and commands never mutate it.
    root:LayoutNode,
}
impl Layout {
    /* Released battleviewwindow.cpp::InitCommonLdl constructs these controls even
     * though their LDL omits objecttype/natural sizes. battleview.ldl inherits
     * ctp_template.ldl art; missing dimensions must come from that actual art,
     * never ad-hoc screenshot fitting. Original popup is752x542, area718x380.
     */
    /// Resolves original source layout, using injected read-only art dimensions.
    ///
    /// # Errors
    /// Rejects absent nodes or unavailable required natural-size artwork.
    pub fn new(book:&LayoutBook,mut image_size:impl FnMut(&str)->Option<(u32,u32)>)->Result<Self,GameplayError> {
        let mut root=book.resolve("BattleViewWindow")?;
        for node in &mut root.children {
            if node.integer("widthpix").is_some()&&node.integer("heightpix").is_some() {continue;}
            let size=node.field("image00").and_then(&mut image_size).ok_or_else(||asset_error(format!("missing battle control dimensions: {}",node.name)))?;
            for (key,value) in [("widthpix",size.0),("heightpix",size.1)] {if node.integer(key).is_none() {node.fields.insert(key.to_owned(),value.to_string());}}
        }
        Ok(Self {root})
    }
    /// Exact centered original `C3Window` footprint, independent of OS decorations.
    #[must_use]
    pub fn bounds(&self,extent:(u32,u32))->MenuRect {
        let width=u32::try_from(self.root.integer("widthpix").unwrap_or(0_i32)).unwrap_or(0_u32);let height=u32::try_from(self.root.integer("heightpix").unwrap_or(0_i32)).unwrap_or(0_u32);
        MenuRect {x:i32::try_from(extent.0).unwrap_or(i32::MAX).saturating_sub(i32::try_from(width).unwrap_or(i32::MAX)).div_euclid(2_i32),y:i32::try_from(extent.1).unwrap_or(i32::MAX).saturating_sub(i32::try_from(height).unwrap_or(i32::MAX)).div_euclid(2_i32),width,height}
    }
    /// Source node and exact shared native/semantic bounds.
    #[must_use]
    pub fn node(&self,name:&str,extent:(u32,u32))->Option<(&LayoutNode,MenuRect)> {
        let node=self.root.child(name)?;let root=self.bounds(extent);
        Some((node,MenuRect {x:root.x.saturating_add(node.integer("xpix").unwrap_or(0_i32)),y:root.y.saturating_add(node.integer("ypix").unwrap_or(0_i32)),width:u32::try_from(node.integer("widthpix")?).ok()?,height:u32::try_from(node.integer("heightpix")?).ok()?}))
    }
}

/// Presentation-only window lifecycle; Close never alters an authoritative battle.
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct View {
    /// Immutable installed controls shared with input and rendering.
    layout:Layout,
    /// Explicit permitted appearances; no projection/aggregate reconstruction.
    frame:Frame,
    /// Local window dismissal only.
    closed:bool,
    /// Captured native close-button press, canceled on focus loss.
    pressed:bool,
    /// Last explicit audible event for each bounded initial participant token.
    sounded:BTreeMap<String,u64>,
    /// Explicit native/accessibility focus; an unfocused Enter never dismisses.
    focused:bool,
    /// Monotonic playback clock; None is an explicitly frozen diagnostic frame.
    started:Option<Instant>,
}
impl View {
    /// Opens a validated presentation, with no retreat or simulation authority.
    ///
    /// # Errors
    /// Returns the frame-validation error without modifying any game state.
    pub fn new(layout:Layout,frame:Frame)->Result<Self,GameplayError> {frame.validate()?;Ok(Self {layout,frame,closed:false,pressed:false,sounded:BTreeMap::new(),focused:false,started:Some(Instant::now())})}
    /// Freezes diagnostics at their explicitly supplied action times, with no sleeps.
    #[must_use]
    pub const fn frozen(mut self)->Self {self.started=None;self}
    /// Whether source action time may advance outside frozen diagnostics.
    #[must_use]
    pub(crate) const fn animating(&self)->bool {self.started.is_some()&&!self.closed}
    /* Released ctp2_source/ctp2_code/gfx/spritesys/battleviewactor.cpp::
     * Process/DrawDirect samples action time before
     * painting a battle scene. Freeze one CURRENT clock sample for the complete
     * modern SDL draw, instead of calling Instant independently inside cached HUD
     * validation and actor painting. Source actor elapsed offsets and explicit
     * death/event ownership remain unchanged; no LDL/style/geometry changes.
     */
    /// Immutable presentation sample; never changes this live view or combat state.
    #[must_use]
    pub(crate) fn sampled_at(&self,elapsed:u64)->Self {
        let mut sampled=self.clone();
        sampled.started=None;
        for actor in &mut sampled.frame.actors {actor.elapsed_ms=actor.elapsed_ms.saturating_add(elapsed);}
        sampled
    }
    /// Monotonic animation time independent of how often SDL rendered a frame.
    #[must_use]
    pub fn elapsed_ms(&self)->u64 {self.elapsed_at(Instant::now())}
    /// Injected time seam for deterministic playback cadence tests.
    fn elapsed_at(&self,now:Instant)->u64 {self.started.map_or(0_u64,|start|u64::try_from(now.saturating_duration_since(start).as_millis()).unwrap_or(u64::MAX))}
    /// Supplied read-only frame, never inferred from unit disappearance.
    #[must_use]
    pub const fn frame(&self)->&Frame {&self.frame}
    /// Installed geometry and original nodes.
    #[must_use]
    pub const fn layout(&self)->&Layout {&self.layout}
    /// Whether this presentation was dismissed, not whether a battle was canceled.
    #[must_use]
    pub const fn closed(&self)->bool {self.closed}
    /* battleviewwindow.cpp::{battleview_ExitButtonActionCallback,
     * RemoveBattleViewAction::Execute,EndBattle} separate window dismissal from
     * the canonical combat. The original Retreat callback requires a live kernel;
     * server atomic combat currently grants no such operation. Retain its source
     * control but explicitly disable it, never forge a post-result retreat.
     */
    /// Shared accessible close action; unavailable Retreat cannot execute.
    pub fn activate(&mut self,id:&str)->bool {if !self.closed&&id=="BattleViewWindow.ExitButton" {self.closed=true;self.pressed=false;true}else{false}}
    /// Captures the same source close rectangle used by native painting.
    pub fn press(&mut self,point:(i32,i32),extent:(u32,u32))->bool {self.pressed=!self.closed&&self.layout.node("ExitButton",extent).is_some_and(|(_,rect)|rect.contains(point.0,point.1));self.focused=self.pressed;self.pressed}
    /// Release must still hit the originally pressed close control.
    pub fn release(&mut self,point:(i32,i32),extent:(u32,u32))->bool {let close=self.pressed&&self.layout.node("ExitButton",extent).is_some_and(|(_,rect)|rect.contains(point.0,point.1));self.pressed=false;close&&self.activate("BattleViewWindow.ExitButton")}
    /// Focus/modal departure cannot retain a close capture.
    pub const fn cancel_press(&mut self) {self.pressed=false;self.focused=false;}
    /// Portable accessible Tab focus on the sole available source action.
    pub const fn focus_close(&mut self) {self.focused=true;}
    /// Enter/Space require explicit focus; unavailable Retreat never becomes default.
    pub fn activate_focused(&mut self)->bool {self.focused&&self.activate("BattleViewWindow.ExitButton")}
    /* battle.cpp::AddUnitAttack -> battleevent.cpp::ProcessAttack plays the
     * actor's GetAttackSoundID once at event start, not once per render frame.
     * ProcessDeath similarly requests the explicitly dying actor's GetDeathSoundID.
     * Return the shared catalog request so existing effect-volume/mixer ownership
     * remains intact. Only explicit supplied events can request combat sounds.
     */
    /// Drains fresh explicit combat cues once, without audio devices or game RNG.
    pub fn take_sounds(&mut self)->Vec<crate::gameplay::audio::SoundRequest> {
        if self.closed {return Vec::new();}
        let mut sounds=Vec::new();for actor in &self.frame.actors {let cue=match actor.action {Action::Attack=>Some(crate::gameplay::audio::UnitSound::Attack),Action::Death=>Some(crate::gameplay::audio::UnitSound::Death),Action::Idle=>None};if let Some(cue)=cue.filter(|_cue|self.sounded.get(&actor.token).is_none_or(|previous|actor.event>*previous)) {self.sounded.insert(actor.token.clone(),actor.event);sounds.push(crate::gameplay::audio::SoundRequest::Unit(actor.unit_type.clone(),cue));}}sounds
    }
    /// Original source controls, captions and exact rectangles for all consumers.
    #[must_use]
    pub fn widgets(&self,book:&LayoutBook,extent:(u32,u32))->Vec<ManagerWidget> {
        if self.closed {return Vec::new();}
        self.layout.root.children.iter().filter(|node|node.name!="BattleViewArea"&&(!matches!(node.name.as_str(),"CityName")||self.frame.city.is_some())).filter_map(|node| {
            let (_,rect)=self.layout.node(&node.name,extent)?;let mut style=node.clone();style.children.clear();
            let label=match node.name.as_str() {
                "AttackersName"=>self.frame.attackers.clone(),"DefendersName"=>self.frame.defenders.clone(),"CityName"=>self.frame.city.clone().unwrap_or_default(),
                "TerrainBonusValue"=>bonus(self.frame.bonuses[0_usize],true),"CityBonusValue"=>bonus(self.frame.bonuses[1_usize],false),"FortBonusValue"=>bonus(self.frame.bonuses[2_usize],true),"FortifiedBonusValue"=>bonus(self.frame.bonuses[3_usize],true),
                _=>node.field("text").map_or_else(String::new,|key|book.label(key).to_owned()),
            };
            let intent=(node.name=="ExitButton").then_some(ManagerIntent::Close);let unavailable=(node.name=="RetreatButton").then(||"Retreat requires an authoritative live-battle action".to_owned());
            Some(ManagerWidget {id:format!("BattleViewWindow.{}",node.name),label,rect,node:style,intent,unavailable,selected:false})
        }).collect()
    }
}
/// `SetupBattle` formats known terrain/fort percentages but city additive points.
fn bonus(value:Option<i32>,percentage:bool)->String {value.map_or_else(||"—".to_owned(),|value|if percentage {format!("+{value}%")}else{format!("+{value}")})}

#[cfg(test)]
mod tests;
