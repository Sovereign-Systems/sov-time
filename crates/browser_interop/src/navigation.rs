// sovereign-rust/v1 {"id":"browser_interop.navigation","purpose":"Isolate browser location, document title, and theme preference access."}

#[cfg(target_arch = "wasm32")]
const THEME_KEY: &str = "sov-time.theme";

/// Current same-origin location without the origin or fragment.
pub fn location() -> (String, String) {
    #[cfg(target_arch = "wasm32")]
    if let Some(window) = web_sys::window() {
        let location = window.location();
        return (
            location.pathname().unwrap_or_default(),
            location.search().unwrap_or_default(),
        );
    }

    ("/".into(), String::new())
}

/// Set the current page title in the browser.
pub fn set_title(_title: &str) {
    #[cfg(target_arch = "wasm32")]
    if let Some(document) = web_sys::window().and_then(|window| window.document()) {
        document.set_title(_title);
    }
}

/// Load a previously chosen visual theme.
pub fn theme_preference() -> &'static str {
    #[cfg(target_arch = "wasm32")]
    if let Some(storage) =
        web_sys::window().and_then(|window| window.local_storage().ok().flatten())
    {
        match storage.get_item(THEME_KEY).ok().flatten().as_deref() {
            Some("dark") => return "dark",
            Some("light") => return "light",
            _ => {}
        }
    }

    "system"
}

/// Remember only an enumerated visual theme.
pub fn save_theme(_theme: &str) {
    #[cfg(target_arch = "wasm32")]
    if let Some(storage) =
        web_sys::window().and_then(|window| window.local_storage().ok().flatten())
    {
        let _ = match _theme {
            "dark" | "light" => storage.set_item(THEME_KEY, _theme),
            "system" => storage.remove_item(THEME_KEY),
            _ => return,
        };
    }
}
