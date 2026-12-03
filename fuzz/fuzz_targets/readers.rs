#![no_main]

use std::path::PathBuf;
use std::sync::OnceLock;

use cervello_core::files::read_toml;
use cervello_core::models::Layout;
use libfuzzer_sys::fuzz_target;

fn layout() -> &'static Layout {
    static LAYOUT: OnceLock<Layout> = OnceLock::new();
    LAYOUT.get_or_init(|| {
        let root: PathBuf = std::env::temp_dir().join("cervello-fuzz-readers");
        let layout = Layout::new(root.join("home"), root.join("vault"), root.join("managed"));
        std::fs::create_dir_all(layout.private()).unwrap();
        std::fs::create_dir_all(layout.preset()).unwrap();
        layout
    })
}

fuzz_target!(|data: &[u8]| {
    let layout = layout();
    let file = layout.preset().join("preset.toml");
    std::fs::write(&file, data).unwrap();
    let _ = read_toml::<cervello_guard::policy::GuardPolicy>(&file);
    let _ = read_toml::<cervello_guard::policy::Settings>(&file);
    let _ = read_toml::<cervello_guard::policy::Sites>(&file);
    let _ = read_toml::<cervello::install::settings::Settings>(&file);
    let _ = cervello::install::preset::check(&file);
    std::fs::write(layout.private().join("registry.toml"), data).unwrap();
    let _ = cervello::install::repos::load(layout);
    if let Ok(text) = std::str::from_utf8(data) {
        let _ = cervello::checks::live::parse(text);
        let _ = cervello_core::clock::parse(text);
        let _ = serde_json::from_str::<cervello_guard::context::Event>(text);
    }
});
