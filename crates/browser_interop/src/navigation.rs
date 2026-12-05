// sovereign-rust/v1 {"id":"browser_interop.navigation","purpose":"Own browser history listeners, location, document presentation, and theme effects."}

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::{JsCast, JsValue, closure::Closure};

#[cfg(target_arch = "wasm32")]
use web_sys::{Document, HtmlAnchorElement, MouseEvent, Window};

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

/// Owns the site's delegated link and browser history listeners.
pub struct SiteNavigation {
    #[cfg(target_arch = "wasm32")]
    window: Window,
    #[cfg(target_arch = "wasm32")]
    document: Document,
    #[cfg(target_arch = "wasm32")]
    click: Closure<dyn FnMut(MouseEvent)>,
    #[cfg(target_arch = "wasm32")]
    traversal: Closure<dyn FnMut()>,
}

impl SiteNavigation {
    /// Observe history changes and handle ordinary links within the product.
    ///
    /// The caller owns the route table and keeps this handle for the app lifetime.
    /// If registration fails, any partial registration is removed and normal
    /// browser navigation remains available.
    pub fn start(
        _is_product_route: fn(&str) -> bool,
        _changed: impl Fn() + 'static,
    ) -> Option<Self> {
        #[cfg(target_arch = "wasm32")]
        {
            use std::rc::Rc;

            let window = web_sys::window()?;
            let document = window.document()?;
            let history = window.history().ok()?;
            let on_change = Rc::new(_changed);
            let on_click = Rc::clone(&on_change);
            let click_window = window.clone();
            let click = Closure::<dyn FnMut(MouseEvent)>::new(move |event| {
                let Some(anchor) = internal_anchor(&event, &click_window, _is_product_route) else {
                    return;
                };
                let target = anchor.href();
                let location = click_window.location();
                if location.href().as_deref() == Ok(target.as_str()) {
                    event.prevent_default();
                    return;
                }
                let (path, search) = self::location();
                if history
                    .push_state_with_url(&JsValue::NULL, "", Some(&target))
                    .is_ok()
                {
                    event.prevent_default();
                    if path == anchor.pathname() && search == anchor.search() {
                        present_route(true);
                    } else {
                        on_click();
                    }
                }
            });
            let traversal = Closure::<dyn FnMut()>::new(move || on_change());
            document
                .add_event_listener_with_callback("click", click.as_ref().unchecked_ref())
                .ok()?;
            if window
                .add_event_listener_with_callback("popstate", traversal.as_ref().unchecked_ref())
                .is_err()
            {
                let _ = document
                    .remove_event_listener_with_callback("click", click.as_ref().unchecked_ref());
                return None;
            }
            Some(Self {
                window,
                document,
                click,
                traversal,
            })
        }
        #[cfg(not(target_arch = "wasm32"))]
        None
    }
}

#[cfg(target_arch = "wasm32")]
fn internal_anchor(
    event: &MouseEvent,
    window: &Window,
    is_product_route: fn(&str) -> bool,
) -> Option<HtmlAnchorElement> {
    if event.default_prevented()
        || !event.cancelable()
        || event.button() != 0
        || event.alt_key()
        || event.ctrl_key()
        || event.meta_key()
        || event.shift_key()
    {
        return None;
    }
    let anchor = event
        .target()?
        .dyn_into::<web_sys::Element>()
        .ok()?
        .closest("#main .site a[href]")
        .ok()??
        .dyn_into::<HtmlAnchorElement>()
        .ok()?;
    let target = anchor.target();
    if anchor.has_attribute("download")
        || (!target.is_empty() && !target.eq_ignore_ascii_case("_self"))
        || window.location().origin().ok()? != anchor.origin()
        || !is_product_route(&anchor.pathname())
    {
        return None;
    }
    let (path, query) = location();
    if path == anchor.pathname() && query == anchor.search() && !anchor.hash().is_empty() {
        return None;
    }
    Some(anchor)
}

impl Drop for SiteNavigation {
    fn drop(&mut self) {
        #[cfg(target_arch = "wasm32")]
        {
            let _ = self
                .document
                .remove_event_listener_with_callback("click", self.click.as_ref().unchecked_ref());
            let _ = self.window.remove_event_listener_with_callback(
                "popstate",
                self.traversal.as_ref().unchecked_ref(),
            );
        }
    }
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

/// Present the committed route after its content has rendered.
pub fn present_route(_focus_content: bool) {
    #[cfg(target_arch = "wasm32")]
    if _focus_content && let Some(window) = web_sys::window() {
        focus_element("content");
        window.scroll_to_with_x_and_y(0.0, 0.0);
    }
    scroll_to_initial_fragment();
}

/// Whether this document can enter fullscreen.
pub fn fullscreen_available() -> bool {
    #[cfg(target_arch = "wasm32")]
    if let Some(document) = web_sys::window().and_then(|window| window.document()) {
        return document.fullscreen_enabled();
    }
    false
}

#[cfg(target_arch = "wasm32")]
struct FullscreenDeadline {
    window: Window,
    timer: i32,
    reject: web_sys::js_sys::Function,
}

#[cfg(target_arch = "wasm32")]
impl Drop for FullscreenDeadline {
    fn drop(&mut self) {
        self.window.clear_timeout_with_handle(self.timer);
        // Settle the losing timeout promise even when the route drops its task.
        let _ = self.reject.call0(&JsValue::UNDEFINED);
    }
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
            let mut deadline = None;
            let timeout = Promise::new(&mut |_, reject| match window
                .set_timeout_with_callback_and_timeout_and_arguments_0(&reject, 2_000)
            {
                Ok(timer) => {
                    deadline = Some(FullscreenDeadline {
                        window: window.clone(),
                        timer,
                        reject,
                    });
                }
                Err(_) => {
                    let _ = reject.call0(&JsValue::UNDEFINED);
                }
            });
            let attempts = Array::of2(&promise, &timeout);
            let _deadline = deadline;
            return JsFuture::from(Promise::race(&attempts)).await.is_ok();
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
