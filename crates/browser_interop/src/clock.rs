// sovereign-rust/v1 {"id":"browser_interop.clock","purpose":"Own the bounded browser interval and release it when playback stops."}

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::closure::Closure;

/// A browser interval whose lifetime owns the callback registration.
pub struct PlaybackClock {
    #[cfg(target_arch = "wasm32")]
    browser: (web_sys::Window, i32, Closure<dyn FnMut()>),
}

impl PlaybackClock {
    /// Register a 100 ms playback beat. Hidden documents skip presentation updates.
    pub fn start(_beat: impl FnMut() + 'static) -> Option<Self> {
        #[cfg(target_arch = "wasm32")]
        {
            use wasm_bindgen::JsCast;
            let window = web_sys::window()?;
            let document = window.document()?;
            let mut beat = _beat;
            let callback = Closure::<dyn FnMut()>::new(move || {
                if !document.hidden() {
                    beat();
                }
            });
            let handle = window
                .set_interval_with_callback_and_timeout_and_arguments_0(
                    callback.as_ref().unchecked_ref(),
                    100,
                )
                .ok()?;
            Some(Self {
                browser: (window, handle, callback),
            })
        }
        #[cfg(not(target_arch = "wasm32"))]
        None
    }
}

impl Drop for PlaybackClock {
    fn drop(&mut self) {
        #[cfg(target_arch = "wasm32")]
        self.browser.0.clear_interval_with_handle(self.browser.1);
    }
}
