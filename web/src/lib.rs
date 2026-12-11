use gpui_kit::platform;
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn boot() {platform::web_init();}
