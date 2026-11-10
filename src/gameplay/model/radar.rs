//! Presentation-only radar preferences, independent of authoritative gameplay state.

/// The seven released radar-window switches, in constructor order.
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum RadarOption {
    /// Display current authorized unit contacts.
    Units,
    /// Display known cities.
    Cities,
    /// Display known national borders.
    Borders,
    /// Apply the original radar sampling filter.
    Filter,
    /// Display authorized trade-route cells, never guessed endpoint lines.
    Trade,
    /// Distinguish terrain types rather than land/water only.
    Terrain,
    /// Leave only the source top strip visible.
    Minimize,
}

/// Local UI state retained across snapshots; never a server command or permission.
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
#[expect(clippy::struct_excessive_bools,reason="Six independent released profile switches plus window minimization are orthogonal presentation flags, not a state machine")]
pub struct RadarPreferences {
    /// Current authorized unit contacts are visible.
    pub units:bool,
    /// Known city markers are visible.
    pub cities:bool,
    /// Known owner boundaries are visible.
    pub borders:bool,
    /// Original radar sampling filter is enabled.
    pub filter:bool,
    /// Authorized route cells are visible when actually supplied.
    pub trade:bool,
    /// Known terrain types are distinguished.
    pub terrain:bool,
    /// Window is moved below the screen except its top strip.
    pub minimized:bool,
}
impl Default for RadarPreferences {
    fn default()->Self {
        /* Released ctp2_source/ctp2_code/ui/aui_ctp2/radarmap.cpp::RadarMap::InitCommon reads
         * ProfileDB::GetDisplay{Units,Cities,Borders,Filter,Trade,Terrain};
         * ctp2_source/ctp2_code/ctp/userprofile.txt and installed ctp2_program/ctp/userprofile.txt
         * set all six Yes. ui/interface/radarwindow.cpp::radarwindow_Initialize
         * initializes Button1..6 from those flags; MinimizeCallback starts off.
         * These are client presentation defaults, not grants of hidden knowledge.
         */
        Self {units:true,cities:true,borders:true,filter:true,trade:true,terrain:true,minimized:false}
    }
}
impl RadarPreferences {
    /// Reads a switch without collapsing unavailable underlying observations to zero.
    #[must_use]
    pub const fn enabled(self,option:RadarOption)->bool {
        match option {RadarOption::Units=>self.units,RadarOption::Cities=>self.cities,RadarOption::Borders=>self.borders,RadarOption::Filter=>self.filter,RadarOption::Trade=>self.trade,RadarOption::Terrain=>self.terrain,RadarOption::Minimize=>self.minimized}
    }
    /// Changes only a local presentation flag.
    pub const fn toggle(&mut self,option:RadarOption) {
        let value=match option {RadarOption::Units=>&mut self.units,RadarOption::Cities=>&mut self.cities,RadarOption::Borders=>&mut self.borders,RadarOption::Filter=>&mut self.filter,RadarOption::Trade=>&mut self.trade,RadarOption::Terrain=>&mut self.terrain,RadarOption::Minimize=>&mut self.minimized};*value= !*value;
    }
}
