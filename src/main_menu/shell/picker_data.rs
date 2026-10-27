//! Original CTP2 picker value tables.

/// Original nation values from `civilisation.txt`, excluding barbarians.
pub(super) const NATION_VALUES: &[&str] = &[
    "GREEKS",
    "AMERICANS",
    "SCOTS",
    "IRISH",
    "ENGLISH",
    "NATIVE AMERICANS",
    "GERMANS",
    "FRENCH",
    "JAPANESE",
    "CHINESE",
    "RUSSIANS",
    "SPANIARDS",
    "PORTUGUESE",
    "DUTCH",
    "VIKINGS",
    "ROMANS",
    "EGYPTIANS",
    "PERSIANS",
    "TURKS",
    "PHOENICIANS",
    "WELSH",
    "CUBANS",
    "ZULUS",
    "HEBREWS",
    "ASSYRIANS",
    "INDIANS",
    "THAI",
    "POLYNESIANS",
    "INDONESIANS",
    "POLISH",
    "INCANS",
    "MAYANS",
    "CANADIANS",
    "NIGERIANS",
    "KOREANS",
    "BRAZILIANS",
    "AUSTRALIANS",
    "MEXICANS",
    "ETHIOPIANS",
    "MONGOLS",
    "NICARAGUANS",
];

/* Released ctp2_source/ctp2_code/ui/interface/spnewgametribescreen.cpp::
 * spnewgametribescreen_Initialize builds tribes from the civilization database;
 * spnewgamepopups.ldl::SPNewGameTribeScreen uses singular labels while selected
 * empire display uses plurals. ctp2/ctp2_data/default/gamedata/civilisation.txt
 * and ctp2/ctp2_data/english/gamedata/civ_str.txt provide these exact IDs/strings.
 * Keep installation variants explicit: POLISH is a label here, not a record ID.
 * Server internal/gameplay/rules/city_naming.go::Resolve accepts canonical IDs.
 */
/// Canonical installed civilisation.txt IDs in the same order as the source picker.
///
/// The released English installation calls JAMAICA's localized nation Polish;
/// retain that installation's ID rather than inventing a POLISH server record.
/// Other nontrivial IDs include SCOTTISH, `NATIVE_AMERICAN`, KOREA and NICARAGUAN.
pub(super) const NATION_IDS: &[&str] = &[
    "GREEK", "AMERICANS", "SCOTTISH", "IRISH", "ENGLISH", "NATIVE_AMERICAN",
    "GERMAN", "FRENCH", "JAPANESE", "CHINESE", "RUSSIAN", "SPANISH",
    "PORTUGUESE", "DUTCH", "VIKING", "ROMAN", "EGYPTIAN", "PERSIAN",
    "TURKISH", "PHOENICIAN", "WELSH", "CUBAN", "ZULU", "HEBREW",
    "ASSYRIAN", "INDIAN", "THAI", "POLYNESIAN", "INDONESIAN", "JAMAICA",
    "INCAN", "MAYAN", "CANADIANS", "NIGERIAN", "KOREA", "BRAZIL",
    "AUSTRALIA", "MEXICO", "ETHIOPIA", "MONGOL", "NICARAGUAN",
];

/// Original singular tribe labels shown by `SPNewGameTribeScreen`.
pub(super) const NATION_PICKER_LABELS: &[&str] = &[
    "Greek",
    "American",
    "Scottish",
    "Irish",
    "English",
    "Native American",
    "German",
    "French",
    "Japanese",
    "Chinese",
    "Russian",
    "Spaniard",
    "Portuguese",
    "Dutch",
    "Viking",
    "Roman",
    "Egyptian",
    "Persian",
    "Turk",
    "Phoenician",
    "Welsh",
    "Cuban",
    "Zulu",
    "Hebrew",
    "Assyrian",
    "Indian",
    "Thai",
    "Polynesian",
    "Indonesian",
    "Polish",
    "Incan",
    "Mayan",
    "Canadian",
    "Nigerian",
    "Korean",
    "Brazilian",
    "Australian",
    "Mexican",
    "Ethiopian",
    "Mongol",
    "Nicaraguan",
];

/// Default male leader names from `civilisation.txt` + `civ_str.txt`.
pub(super) const NATION_LEADER_NAMES: &[&str] = &[
    "Alexander the Great",
    "George Washington",
    "William Wallace",
    "Brian Boru",
    "Winston Churchill",
    "Sitting Bull",
    "Frederick",
    "Napoleon Bonaparte",
    "Minamoto",
    "Sun Tzu",
    "Ivan The Terrible",
    "Ferdinand",
    "Vasco da Gama",
    "Willem I",
    "Sweyn Forkbeard",
    "Julius Caesar",
    "Ramses",
    "Cyrus the Great",
    "Osman I",
    "Hiram",
    "Owain Glyndwr",
    "Jose Marti",
    "Shaka Zulu",
    "David",
    "Tiglath-pileser III",
    "Mohandas Gandhi",
    "Yot Fa",
    "Kamehameha",
    "Airlangga",
    "Lech Walesa",
    "Viracocha",
    "Hunahpu",
    "Pierre Trudeau",
    "Azikiwe",
    "Yi Songgye",
    "Manuel Deodoro da Fonseca",
    "Gough Whitlam",
    "Santa Anna",
    "Haile Selassie I",
    "Genghis Khan",
    "Moctezuma II",
];

/// Original difficulty picker values.
pub(super) const DIFFICULTIES: &[&str] = &[
    "Beginner",
    "Easy",
    "Medium",
    "Hard",
    "Very Hard",
    "Impossible",
];

/// Original barbarian risk companion column values instantiated by source.
pub(super) const BARBARIAN_RISKS: &[&str] = &["Ruins Only", "Bandits", "Raiders", "Marauders"];
/// Original map-size values.
pub(super) const MAP_SIZES: &[&str] = &["Small", "Regular", "Huge", "Gigantic"];
/// Original world-shape values.
pub(super) const WORLD_SHAPES: &[&str] = &["Earth World", "Doughnut World", "Flat World"];
/// Supported opponent/player presets before launch.
pub(super) const PLAYER_COUNTS: &[&str] = &["3", "4", "5", "6", "7", "8"];
/// Rule toggles surfaced by the original shell rules popup.
pub(super) const RULE_PRESETS: &[&str] = &["Bloodlust - Off", "Pollution - Off"];

/// Legal base-game resolution choices: `display_DisplayModeCallback` accepts 800x600 plus
/// display modes at least 1024x768 and rejects 640x480.
pub(super) const RESOLUTIONS: &[&str] = &[
    "800 x 600",
    "1024 x 768",
    "1152 x 864",
    "1280 x 720",
    "1280 x 768",
    "1280 x 800",
    "1280 x 960",
    "1280 x 1024",
    "1360 x 768",
    "1366 x 768",
    "1440 x 900",
    "1600 x 900",
    "1600 x 1200",
    "1680 x 1050",
    "1920 x 1080",
    "1920 x 1200",
    "2560 x 1440",
    "2560 x 1600",
    "3840 x 2160",
];

/// Music tracks listed by `MusicTrackScreen.TrackNames`.
pub(super) const MUSIC_TRACKS: &[&str] = &[
    "A Fortiori",
    "Pacari Tampu",
    "Amaethon",
    "A'tugewinu",
    "Summum Bonum",
    "Casus Belli",
    "Ankh Djet",
    "Shaolin San",
    "Quiet Outback",
    "Kali Dance",
];
