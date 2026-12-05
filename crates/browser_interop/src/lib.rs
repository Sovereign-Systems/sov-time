// sovereign-rust/v1 {"id":"browser_interop.root","purpose":"Compose hosted browser adapter modules and their deliberate public facade."}

//! Hosted browser input, navigation, persistence, and playback adapters.
//!
//! Task-text parsing and versioned scenario conversion own bounded input
//! translation. Browser effects remain in navigation, file-selection, and clock
//! adapters. Domain task validation and scheduling remain outside this crate.
//! Public parser and error paths are preserved through explicit reexports.

mod task_text;
pub use task_text::{TaskTextError, parse_task_text};

mod scenario_file;

pub use scenario_file::{
    MAX_SCENARIO_BYTES, ScenarioFile, ScenarioFileError, ScenarioImportError, SelectedScenario,
    clear_file_selection, decode_scenario_file, encode_scenario_file, format_task_rows,
    scenario_download_url, take_scenario_selection,
};

mod navigation;
pub use navigation::{
    SiteNavigation, focus_element, fullscreen_available, location, present_route, save_theme,
    scroll_to_initial_fragment, set_description, set_title, theme_preference, toggle_fullscreen,
};

mod clock;
pub use clock::PlaybackClock;
