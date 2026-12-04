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
        if let Ok(Some(meta)) = document.query_selector("meta[property='og:title']") {
            let _ = meta.set_attribute("content", _title);
        }
    }
}

/// Set the visible route's description and its Open Graph counterpart.
pub fn set_description(_description: &str) {
    #[cfg(target_arch = "wasm32")]
    if let Some(document) = web_sys::window().and_then(|window| window.document()) {
        for selector in [
            "meta[name='description']",
            "meta[property='og:description']",
        ] {
            if let Ok(Some(meta)) = document.query_selector(selector) {
                let _ = meta.set_attribute("content", _description);
            }
        }
    }
}

/// Restore keyboard focus to the named control.
pub fn focus_element(_element_id: &str) {
    #[cfg(target_arch = "wasm32")]
    {
        use wasm_bindgen::JsCast;

        if let Some(element) = web_sys::window()
            .and_then(|window| window.document())
            .and_then(|document| document.get_element_by_id(_element_id))
            .and_then(|element| element.dyn_into::<web_sys::HtmlElement>().ok())
        {
            let _ = element.focus();
        }
    }
}

/// Follow a product fragment once the client has rendered its destination.
pub fn scroll_to_initial_fragment() {
    #[cfg(target_arch = "wasm32")]
    if let Some(window) = web_sys::window()
        && let Ok(fragment) = window.location().hash()
        && let Some(
            id @ ("content" | "live-comparison" | "edf" | "rm" | "dm" | "collaboration"
            | "scenario-results"),
        ) = fragment.strip_prefix('#')
        && let Some(element) = window
            .document()
            .and_then(|document| document.get_element_by_id(id))
    {
        element.scroll_into_view();
    }
}

/// Whether this document can enter fullscreen.
pub fn fullscreen_available() -> bool {
    #[cfg(target_arch = "wasm32")]
    if let Some(document) = web_sys::window().and_then(|window| window.document()) {
        return document.fullscreen_enabled();
    }
    false
}

/// Toggle fullscreen for the identified element and observe browser rejection.
pub async fn toggle_fullscreen(_element_id: &str) -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        use wasm_bindgen::{JsCast, JsValue};
        use web_sys::js_sys::{Array, Function, Promise, Reflect, futures::JsFuture};

        let Some(window) = web_sys::window() else {
            return false;
        };
        let Some(document) = window.document() else {
            return false;
        };
        let Some(element) = document.get_element_by_id(_element_id) else {
            return false;
        };
        // The current Web APIs return promises. Observe the promise rather than
        // treating a successful synchronous invocation as an accepted request.
        let (target, method): (JsValue, &str) =
            if document.fullscreen_element() == Some(element.clone()) {
                (document.into(), "exitFullscreen")
            } else {
                (element.into(), "requestFullscreen")
            };
        let request = Reflect::get(&target, &JsValue::from_str(method))
            .and_then(|value| value.dyn_into::<Function>())
            .and_then(|function| function.call0(&target))
            .and_then(|value| value.dyn_into::<Promise>());
        if let Ok(promise) = request {
            let mut timer = None;
            let timeout = Promise::new(&mut |_, reject| {
                timer = window
                    .set_timeout_with_callback_and_timeout_and_arguments_0(&reject, 2_000)
                    .ok();
                if timer.is_none() {
                    let _ = reject.call0(&JsValue::UNDEFINED);
                }
            });
            let attempts = Array::of2(&promise, &timeout);
            let switched = JsFuture::from(Promise::race(&attempts)).await.is_ok();
            if let Some(timer) = timer {
                window.clear_timeout_with_handle(timer);
            }
            return switched;
        }
    }
    false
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
