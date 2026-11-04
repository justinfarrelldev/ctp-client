//! Projected fractional HP authority; compatibility ceilings never drive bars.
use core::cmp::Ordering;
use serde_json::Value;

/* Released ctp2_source/ctp2_code/ui/interface/UnitControlPanel.cpp::
 * HealthBarActionCallback and unitmanager.cpp::UnitManager::DrawHealthBar read
 * double GetHP()/max HP, truncate filled width, and use0.333/0.666 thresholds.
 * controlpanel.ldl MULTIPLE_SELECTION / unitmanager.ldl::Health keep existing
 * geometry/colors. Server docs/cell-combat-health-authority.md projects only
 * OWN exact_health (legacy) or native_health (native); health is their CEILING
 * mirror. Read the sole versioned current value, never repair/merge children,
 * substitute a mirror for malformed authority, or infer foreign private HP.
 */
/// Validated projected ratio, shared by map cohorts and individual HUD bars.
#[expect(clippy::float_arithmetic,reason="Finite server HP ratios preserve source double semantics; no mirror substitutes for an exact child")]
pub(in crate::gameplay) fn ratio(facts:&Value)->Option<f64> {
    let legacy=facts.get("exact_health");let native=facts.get("native_health");
    if legacy.is_none()&&native.is_none() {
        facts["max_health"].as_u64().filter(|maximum|*maximum>0_u64)?;
        let maximum=facts["max_health"].as_f64()?;
        let current=match facts.get("health") {None=>0.0_f64,Some(value)=>{value.as_u64()?;value.as_f64()?}};
        return Some(current.min(maximum)/maximum);
    }
    let (child,version)=match (legacy,native) {(Some(child),None)=>(child,"ctp2-legacy-cell-exact-health-v1"),(None,Some(child))=>(child,"ctp2-source-unit-health-v1"),_=>return None};
    if child["version"].as_str()!=Some(version) {return None;}
    let current=child["current"].as_f64()?;let maximum=u32::try_from(facts["max_health"].as_u64()?).ok()?;
    if maximum==0_u32||maximum>0x7FFF_FFFF_u32||!current.is_finite()||current<0.0_f64||current>f64::from(maximum) {return None;}
    let mirror=match facts.get("health") {None=>0_u32,Some(value)=>u32::try_from(value.as_u64()?).ok()?};
    if current.ceil().partial_cmp(&f64::from(mirror))!=Some(Ordering::Equal) {return None;}
    Some(current/f64::from(maximum))
}
/// Source truncation of a validated ratio, without lossy floating-point casts.
#[expect(clippy::float_arithmetic,reason="A finite validated ratio scales the source pixel width")]
pub(in crate::gameplay) fn filled(fraction:f64,width:u32)->u32 {
    let target=fraction*f64::from(width);let mut low=0_u32;let mut high=width;
    // Bounded binary search gives floor(width*fraction) without lossy float casts.
    while low<high {let distance=high.saturating_sub(low);let mid=low.saturating_add(distance.div_euclid(2_u32)).saturating_add(distance.rem_euclid(2_u32));if f64::from(mid)<=target {low=mid;}else{high=mid.saturating_sub(1_u32);}}
    low
}
/// Individual HUD bars use source thirds, unlike the map's quarter thresholds.
pub(super) fn bar(facts:&Value,width:u32)->Option<(u32,(u8,u8,u8))> {
    let fraction=ratio(facts)?;
    let color=if fraction>0.666_f64 {(0_u8,255_u8,0_u8)}else if fraction>0.333_f64 {(255_u8,255_u8,0_u8)}else{(255_u8,0_u8,0_u8)};
    Some((filled(fraction,width),color))
}

#[cfg(test)]
mod tests {
    use crate::gameplay::{server::ServerUnitProjection,ui_model::stack::health_bar};
    use serde_json::json;
    #[test]
    fn cell_combat_health_uses_one_exact_authority_not_its_ceiling() {
        for (field,version) in [("exact_health","ctp2-legacy-cell-exact-health-v1"),("native_health","ctp2-source-unit-health-v1")] {
            let mut source=ServerUnitProjection {facts:json!({"health":4_u8,"max_health":10_u8}),..ServerUnitProjection::default()};source.facts[field]=json!({"version":version,"current":3.25_f64});
            assert_eq!(health_bar(Some(&source),96_u32),Some((31_u32,(255_u8,0_u8,0_u8))),"source fractional width/threshold, not ceiling4/10");
            source.facts["health"]=json!(7_u8);source.facts[field]["current"]=json!(6.5_f64);assert_eq!(health_bar(Some(&source),96_u32),Some((62_u32,(255_u8,255_u8,0_u8))),"fractional yellow must not turn ceiling-mirror green");
        }
    }
    #[test]
    fn cell_combat_health_unknown_invalid_twin_or_unprojected_authority_stays_unknown() {
        for case in 0_u8..7_u8 {
            let mut source=ServerUnitProjection {facts:json!({"health":4_u8,"max_health":10_u8,"exact_health":{"version":"ctp2-legacy-cell-exact-health-v1","current":3.25_f64}}),..ServerUnitProjection::default()};
            match case {0_u8=>source.facts["native_health"]=json!({"version":"ctp2-source-unit-health-v1","current":3.25_f64}),1_u8=>source.facts["exact_health"]["version"]=json!("future"),2_u8=>source.facts["exact_health"]["current"]=json!(-1_i8),3_u8=>source.facts["exact_health"]["current"]=json!(11_u8),4_u8=>source.facts["health"]=json!(5_u8),5_u8=>source.facts["max_health"]=json!(0_u8),_=>source.facts=json!({"id":"visible-enemy"})}
            assert!(health_bar(Some(&source),96_u32).is_none(),"unknown/private/malformed HP case{case} cannot use a guessed ceiling");
        }
        let source=ServerUnitProjection {facts:json!({"max_health":10_u8,"exact_health":{"version":"ctp2-legacy-cell-exact-health-v1","current":0_u8}}),..ServerUnitProjection::default()};assert_eq!(health_bar(Some(&source),96_u32),Some((0_u32,(255_u8,0_u8,0_u8))),"Go omitempty mirror zero remains known zero");
        let negative_zero=ServerUnitProjection {facts:json!({"max_health":10_u8,"exact_health":{"version":"ctp2-legacy-cell-exact-health-v1","current":-0.0_f64}}),..ServerUnitProjection::default()};assert_eq!(health_bar(Some(&negative_zero),96_u32).map(|bar|bar.0),Some(0_u32),"finite signed zero has the same integer ceiling");
    }
}
