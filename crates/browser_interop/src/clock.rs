// sovereign-rust/v1 {"id":"browser_interop.clock","purpose":"Own the bounded browser interval and release it when playback stops."}

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::closure::Closure;

/// A browser interval whose lifetime owns the callback registration.
pub struct PlaybackClock {
    #[cfg(target_arch = "wasm32")]
    browser: BrowserClock,
}

#[cfg(target_arch = "wasm32")]
struct BrowserClock {
    window: web_sys::Window,
    document: web_sys::Document,
    handle: i32,
    _beat: Closure<dyn FnMut()>,
    visibility: Closure<dyn FnMut()>,
}

impl PlaybackClock {
    /// Register a 100 ms playback beat and report when its document becomes hidden.
    pub fn start(_beat: impl FnMut() + 'static, _hidden: impl FnMut() + 'static) -> Option<Self> {
        #[cfg(target_arch = "wasm32")]
        {
            use wasm_bindgen::JsCast;
            let window = web_sys::window()?;
            let document = window.document()?;
            let beat_document = document.clone();
            let mut beat = _beat;
            let callback = Closure::<dyn FnMut()>::new(move || {
                if !beat_document.hidden() {
                    beat();
                }
            });
            let visibility_document = document.clone();
            let mut hidden = _hidden;
            let visibility = Closure::<dyn FnMut()>::new(move || {
                if visibility_document.hidden() {
                    hidden();
                }
            });
            let handle = window
                .set_interval_with_callback_and_timeout_and_arguments_0(
                    callback.as_ref().unchecked_ref(),
                    100,
                )
                .ok()?;
            if document
                .add_event_listener_with_callback(
                    "visibilitychange",
                    visibility.as_ref().unchecked_ref(),
                )
                .is_err()
            {
                window.clear_interval_with_handle(handle);
                return None;
            }
            Some(Self {
                browser: BrowserClock {
                    window,
                    document,
                    handle,
                    _beat: callback,
                    visibility,
                },
            })
        }
        #[cfg(not(target_arch = "wasm32"))]
        None
    }
}

impl Drop for PlaybackClock {
    fn drop(&mut self) {
        #[cfg(target_arch = "wasm32")]
        {
            use wasm_bindgen::JsCast;

            self.browser
                .window
                .clear_interval_with_handle(self.browser.handle);
            let _ = self.browser.document.remove_event_listener_with_callback(
                "visibilitychange",
                self.browser.visibility.as_ref().unchecked_ref(),
            );
        }
    }
}
