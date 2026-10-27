//! Translate source display choices once at Launch, never during server retries.
use super::{CustomMapField, GameSetupField, GameSetupState};
use crate::gameplay::{
    GameplayError,
    setup::{GameSetup, MapSettings},
};
use crate::main_menu::shell::{picker_data::NATION_IDS, pickers};

/// Captures exact current controls, rejecting labels absent from source pickers.
pub(super) fn options(state: &GameSetupState) -> Result<GameSetup, GameplayError> {
    /* Released ctp2_source/ctp2_code/ui/interface/spnewgamescreen.cpp::
     * spnewgamescreen_startPress reads Name then PostStartGameAction;
     * ctp/civapp.cpp::StartGameAction::Execute -> CivApp::StartGame/
     * InitializeGame -> gs/utility/gameinit.cpp::gameinit_Initialize uses ProfileDB.
     * spnewgametribescreen.cpp::spnewgametribescreen_removeMyWindow and
     * spnewgametribescreen_setTribeIndex retain civ and editable leader.
     * spnewgamediffscreen.cpp::setDifficulty1/setDifficulty2 retain independent
     * difficulty/risk; spnewgameplayersscreen.cpp::removeMyWindow counts one
     * extra internal barbarian slot (not an extra competitive participant).
     * spnewgamemapsizescreen.cpp::setMapSizeIndex maps SMALL/MEDIUM/LARGE/
     * GIGANTIC; spnewgamemapshapescreen.cpp::setMapShapeIndex maps wrap flags.
     * english/uidata/layouts/spnewgame.ldl::SPNewGameWindow.{Name,StartButton}
     * and spnewgamepopups.ldl::SPNewGame{Tribe,Diff,Players,MapSize,MapShape}Screen
     * establish these controls. Server d05750d uses canonical civilization
     * record IDs, small/medium/large/huge and earth/donut/flat. Flat explicitly
     * clears both axes: do not preserve retail's empty case2 wrap-state bug.
     * Snapshot all choices together; leave current layout/scaling untouched.
     */
    let setup = GameSetup {
        country: wire(state, GameSetupField::Nation, NATION_IDS)?,
        leader_name: state.leader_name.clone(),
        empire_count: state
            .players
            .parse()
            .map_err(|_invalid_count| invalid_selection())?,
        difficulty: wire(
            state,
            GameSetupField::Difficulty,
            &[
                "beginner",
                "easy",
                "medium",
                "hard",
                "very-hard",
                "impossible",
            ],
        )?,
        barbarian_risk: wire(
            state,
            GameSetupField::BarbarianRisk,
            &[
                "villages-only",
                "boring-hordes",
                "decent-hordes",
                "raging-hordes",
            ],
        )?,
        map_size: wire(
            state,
            GameSetupField::MapSize,
            &["small", "medium", "large", "huge"],
        )?,
        map_shape: wire(
            state,
            GameSetupField::WorldShape,
            &["earth", "donut", "flat"],
        )?,
        bloodlust: state.rule_enabled(0_usize),
        pollution: state.rule_enabled(1_usize),
        map: MapSettings {
            wet_dry: state.custom_map_value(CustomMapField::WetDry),
            warm_cold: state.custom_map_value(CustomMapField::WarmCold),
            ocean_land: state.custom_map_value(CustomMapField::OceanLand),
            island_continent: state.custom_map_value(CustomMapField::IslandContinent),
            homogeneous_diverse: state.custom_map_value(CustomMapField::HomoDiverse),
            trade_goods: state.custom_map_value(CustomMapField::GoodCount),
        },
    };
    setup.validate()?;
    Ok(setup)
}
/// Match exact picker membership; no first/closest/default country substitution.
fn wire(
    state: &GameSetupState,
    field: GameSetupField,
    ids: &[&str],
) -> Result<String, GameplayError> {
    let index = pickers::setup_options(field)
        .iter()
        .position(|label| *label == state.selected(field))
        .ok_or_else(invalid_selection)?;
    ids.get(index)
        .map(|id| (*id).to_owned())
        .ok_or_else(invalid_selection)
}
/// Fixed diagnostic excludes arbitrary labels or credential-bearing data.
fn invalid_selection() -> GameplayError {
    GameplayError::Setup {stage:"setup options".to_owned(),status:None,message:"A New Game selection is unavailable. Please select it again; no server setup was created.".to_owned()}
}

#[cfg(test)]
mod tests;
