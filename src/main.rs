#[cfg(all(target_arch = "wasm32", feature = "web"))]
mod web_app;

#[cfg(all(target_arch = "wasm32", feature = "web"))]
fn main() {
    dioxus::launch(web_app::App);
}

#[cfg(not(all(target_arch = "wasm32", feature = "web")))]
fn main() {
    println!("PnM is a WebAssembly application. Run it with `dx serve --web`.");
}
