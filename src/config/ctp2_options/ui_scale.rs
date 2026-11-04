//! Bounded gameplay-only UI scale preference; stored as integer percent.
use serde::{Deserialize,Serialize};

/// Exact hundredths avoid float equality/NaN/round-trip problems in preferences.
#[derive(Debug,Clone,Copy,PartialEq,Eq,Serialize,Deserialize)]
#[serde(try_from="u16",into="u16")]
pub struct UiScale(u16);
impl Default for UiScale { fn default()->Self { Self(100_u16) } }
impl UiScale {
    /// Accepts the complete user-requested0.25x..4x range, in one-percent steps.
    #[must_use]
    pub const fn from_percent(value:u16)->Option<Self> { if value>=25_u16&&value<=400_u16 {Some(Self(value))}else{None} }
    /// Persisted exact percent;100 is the original native-sized HUD.
    #[must_use]
    pub const fn percent(self)->u16 {self.0}
    /// Positive finite multiplier at the SDL presentation boundary only.
    #[must_use]
    #[expect(clippy::float_arithmetic,reason="SDL requires a float scale; validated integer percent is finite, positive and bounded25..400")]
    pub fn factor(self)->f32 {f32::from(self.0)/100.0_f32}
    /// Stable caption used by native rendering and accessible descriptors.
    #[must_use]
    pub fn label(self)->String {format!("{}.{:02}×",self.0.div_euclid(100_u16),self.0.rem_euclid(100_u16))}
}
impl TryFrom<u16> for UiScale {
    type Error=&'static str;
    fn try_from(value:u16)->Result<Self,Self::Error> {Self::from_percent(value).ok_or("UI scale must be25..400 percent")}
}
impl From<UiScale> for u16 {fn from(value:UiScale)->Self {value.0}}

#[cfg(test)]
mod tests {
    use super::UiScale;
    #[test]
    fn ui_scale_bounds_labels_and_exact_serde_round_trip() {
        for percent in [25_u16,100_u16,175_u16,400_u16] {
            let scale=UiScale::from_percent(percent).expect("valid bound");
            assert_eq!(serde_json::from_str::<UiScale>(&serde_json::to_string(&scale).expect("encode")).expect("decode"),scale,"exact integer preference round trip");
        }
        for percent in [0_u16,24_u16,401_u16,u16::MAX] {assert!(UiScale::from_percent(percent).is_none(),"out-of-range scale rejected");}
        assert_eq!(UiScale::default().label(),"1.00×","native default");
        assert_eq!(UiScale::from_percent(25_u16).expect("minimum").label(),"0.25×","minimum caption");
    }
    #[test]
    fn old_graphics_profiles_default_to_native_ui_without_losing_other_options() {
        let mut value=serde_json::to_value(super::super::Ctp2GraphicsOptions::default()).expect("profile");
        value.as_object_mut().expect("graphics").remove("ui_scale_percent");
        let options:super::super::Ctp2GraphicsOptions=serde_json::from_value(value).expect("old profile");
        assert_eq!(options.ui_scale,UiScale::default(),"missing field preserves old native scale");
    }
}
