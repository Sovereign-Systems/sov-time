// sovereign-rust/v1 {"id":"web.entry","purpose":"Launch the SOV-TIME client in the browser build world."}

#[cfg(target_arch = "wasm32")]
fn main() {
    dioxus::launch(sov_time_web_ui::app);
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    eprintln!("SOV-TIME runs in a browser. Build for wasm32-unknown-unknown.");
}
