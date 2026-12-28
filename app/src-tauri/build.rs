fn main() {
    // Listing the commands makes each one need an explicit permission in capabilities/.
    let manifest = tauri_build::AppManifest::new().commands(&[
        "get_state",
        "select_parameter",
        "set_toggle",
        "set_keep_focus",
    ]);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))
        .expect("failed to run the Tauri build script");
}
