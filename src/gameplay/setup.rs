//! Immutable New Game intent; the server alone generates maps and applies rules.
use super::GameplayError;

/// Original 0..10 coordinates, not computed terrain percentages or climate presets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapSettings {
    /// Wet (0) to dry (10).
    pub wet_dry: i32,
    /// Warm (0) to cold (10).
    pub warm_cold: i32,
    /// Ocean (0) to land (10).
    pub ocean_land: i32,
    /// Islands (0) to continents (10).
    pub island_continent: i32,
    /// Homogeneous (0) to diverse (10).
    pub homogeneous_diverse: i32,
    /// Few (0) to many (10) trade goods.
    pub trade_goods: i32,
}
impl Default for MapSettings {
    fn default() -> Self {
        Self {
            wet_dry: 5,
            warm_cold: 5,
            ocean_land: 3,
            island_continent: 5,
            homogeneous_diverse: 8,
            trade_goods: 5,
        }
    }
}

/// Complete editable setup captured at Launch, using canonical server identifiers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameSetup {
    /// Released civilization record ID; never a translated display label.
    pub country: String,
    /// Explicit civilization leader name; empty requests the server's default.
    pub leader_name: String,
    /// Total non-barbarian participants, including the human.
    pub empire_count: u8,
    /// Server retail difficulty ID.
    pub difficulty: String,
    /// Server retail risk ID, independent of difficulty.
    pub barbarian_risk: String,
    /// Server map-size ID (Small/Regular/Huge/Gigantic -> small/medium/large/huge).
    pub map_size: String,
    /// Server topology ID: earth, donut or flat.
    pub map_shape: String,
    /// Original inverse `AlienEndGame` rule, not conquest-only victory.
    pub bloodlust: bool,
    /// Whether the server should apply pollution mechanics.
    pub pollution: bool,
    /// All six original custom-map slider values.
    pub map: MapSettings,
}
impl Default for GameSetup {
    fn default() -> Self {
        Self {
            country: "ROMAN".to_owned(),
            leader_name: "Julius Caesar".to_owned(),
            empire_count: 5,
            difficulty: "medium".to_owned(),
            barbarian_risk: "boring-hordes".to_owned(),
            map_size: "medium".to_owned(),
            map_shape: "earth".to_owned(),
            bloodlust: false,
            pollution: true,
            map: MapSettings::default(),
        }
    }
}
impl GameSetup {
    /// Checks representable current-server intent before creating an account or game.
    ///
    /// # Errors
    /// Returns a safe setup diagnostic; invalid fields are never defaulted or logged.
    pub fn validate(&self) -> Result<(), GameplayError> {
        let invalid = if !(1_u8..=8_u8).contains(&self.empire_count) {
            Some("Choose between 1 and 8 empires.")
        } else if self.leader_name.trim().chars().count() > 128_usize
            || self.leader_name.chars().any(char::is_control)
        {
            Some("Choose a single-line leader name of at most 128 characters.")
        } else if self.country.is_empty()
            || self.country == "BARBARIAN"
            || self.country.len() > 64_usize
            || !self
                .country
                .bytes()
                .all(|value| value.is_ascii_uppercase() || value == b'_')
        {
            Some("Choose a supported civilization.")
        } else if ![
            "beginner",
            "easy",
            "medium",
            "hard",
            "very-hard",
            "impossible",
        ]
        .contains(&self.difficulty.as_str())
        {
            Some("Choose a supported difficulty.")
        } else if ![
            "villages-only",
            "boring-hordes",
            "decent-hordes",
            "raging-hordes",
        ]
        .contains(&self.barbarian_risk.as_str())
        {
            Some("Choose a supported barbarian risk.")
        } else if !["duel", "small", "medium", "large", "huge"].contains(&self.map_size.as_str()) {
            Some("Choose a supported map size.")
        } else if !["earth", "donut", "flat"].contains(&self.map_shape.as_str()) {
            Some("Choose a supported world shape.")
        } else if [
            &self.map.wet_dry,
            &self.map.warm_cold,
            &self.map.ocean_land,
            &self.map.island_continent,
            &self.map.homogeneous_diverse,
            &self.map.trade_goods,
        ]
        .into_iter()
        .any(|value| !(0_i32..=10_i32).contains(value))
        {
            Some("Choose map slider values between 0 and 10.")
        } else {
            None
        };
        if let Some(message) = invalid {
            return Err(GameplayError::Setup {
                stage: "setup options".to_owned(),
                status: None,
                message: format!("{message} No server setup was created."),
            });
        }
        Ok(())
    }

    /// Exact current server rule tokens; raw slider coordinates preserve direction.
    #[must_use]
    pub fn rules(&self) -> Vec<String> {
        /* Released ctp2_source/ctp2_code/ui/interface/{spnewgamediffscreen.cpp::
         * setDifficulty1/setDifficulty2, spnewgamerulesscreen.cpp::switchPress,
         * custommapscreen.cpp::setValues} write independent profile settings.
         * english/uidata/layouts/spnewgamepopups.ldl::{SPNewGameDiffScreen,
         * SPNewGameRulesScreen} and custommap.ldl::CustomMapWindow define them.
         * Server d05750d internal/game/{retail_setup,starting_advances}.go and
         * internal/world/retail_settings.go consume these exact rules_json keys.
         * Do not locally derive yields, difficulty bonuses or victory outcomes;
         * Bloodlust disables AlienEndGame, not score/diplomacy. Server owns the
         * slider-to-terrain/goods conversion, including homogeneous/diverse.
         */
        vec![
            format!("difficulty:{}", self.difficulty),
            format!("barbarian-risk:{}", self.barbarian_risk),
            format!("bloodlust:{}", if self.bloodlust { "on" } else { "off" }),
            format!("pollution:{}", if self.pollution { "on" } else { "off" }),
            format!("map-wet-dry:{}", self.map.wet_dry),
            format!("map-warm-cold:{}", self.map.warm_cold),
            format!("map-ocean-land:{}", self.map.ocean_land),
            format!("map-island-continent:{}", self.map.island_continent),
            format!("map-homogeneous-diverse:{}", self.map.homogeneous_diverse),
            format!("map-trade-goods:{}", self.map.trade_goods),
        ]
    }
}

#[cfg(test)]
mod tests;
