//! Frame-local health of the exact permitted presented cohort, never hidden units.
use crate::gameplay::{GameplayError,runtime_error,server::ServerUnitProjection,ui_model::stack::health};
use sdl2::{pixels::Color,rect::Rect,render::Canvas,video::Window};

/// Sum of per-member fractions, not an HP-weighted ratio or a cached world fact.
#[derive(Clone,Copy)]
pub(in crate::gameplay::runtime::render) struct Sample {
    /// Validated private/current projected fractions only.
    sum:f64,
    /// Every member must be known; missing data invalidates the whole cohort.
    count:u32,
}
impl Sample {
    /// Captures only health actually present in this viewer's projection.
    pub(in crate::gameplay::runtime::render) fn new(source:Option<&ServerUnitProjection>)->Option<Self> {Some(Self {sum:health::ratio(&source?.facts)?,count:1_u32})}
    /// Combines all and only members sharing this actual presented stack/pose.
    #[expect(clippy::float_arithmetic,reason="Retail CellUnitList::GetAverageHealthPercentage averages member fractions")]
    pub(super) fn merge(self,other:Self)->Option<Self> {Some(Self {sum:self.sum+other.sum,count:self.count.checked_add(other.count)?})}
    /// Retail arithmetic mean, not a total-HP weighted health estimate.
    #[expect(clippy::float_arithmetic,reason="Retail map health divides the sum of validated member fractions by their count")]
    pub(super) fn ratio(self)->f64 {self.sum/f64::from(self.count)}
    /* Released gfx/spritesys/UnitActor.cpp::DrawHealthBar at1741–1946 uses the
     * actual sprite shield hotpoint and MAPICON_HERALD width: black4px frame,
     * inset1px, truncated fraction, thresholds<.25 red/<.50 orange/<.75 yellow.
     * Colors00.txt COLOR_ORANGE is255/179/69 (not the HUD's thirds/yellow).
     * gs/world/cellunitlist.cpp::GetAverageHealthPercentage supplies the arithmetic mean
     * for stacked units. Use only permitted PRESENTED members (traveling groups
     * stay separate); unlike retail GetShowEnemyHealth we cannot reveal HP the
     * server withheld. No LDL defines map-actor health; existing shield anchors
     * are unchanged and no unknown/private member becomes a full green bar.
     */
    /// Exact current source pixel width/color, shared by retained/direct painters.
    pub(super) fn pixels(self,width:u32)->(u32,Color) {
        let ratio=self.ratio();let color=if ratio<0.25_f64 {Color::RGB(255_u8,0_u8,0_u8)}else if ratio<0.50_f64 {Color::RGB(255_u8,179_u8,69_u8)}else if ratio<0.75_f64 {Color::RGB(255_u8,255_u8,0_u8)}else{Color::RGB(0_u8,255_u8,0_u8)};
        (health::filled(ratio,width.saturating_sub(2_u32)),color)
    }
    /// Draws the retail map bar independently of UI scaling and portrait styling.
    pub(super) fn draw(self,canvas:&mut Canvas<Window>,x:i32,y:i32,width:u32)->Result<(),GameplayError> {
        let (filled,color)=self.pixels(width);
        canvas.set_draw_color(Color::RGB(0_u8,0_u8,0_u8));canvas.fill_rect(Rect::new(x,y.saturating_sub(4_i32),width,4_u32)).map_err(runtime_error)?;
        if filled>0_u32 {canvas.set_draw_color(color);canvas.fill_rect(Rect::new(x.saturating_add(1_i32),y.saturating_sub(3_i32),filled,2_u32)).map_err(runtime_error)?;}
        Ok(())
    }
}
