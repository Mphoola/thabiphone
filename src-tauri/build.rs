fn main() {
    let windows = std::env::var("CARGO_CFG_WINDOWS").is_ok();
    let msvc = std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|name| name == "msvc");
    if !(windows && msvc) {
        return tauri_build::build();
    }
    // Tauri gives its manifest only to the app. Windows then refuses to start
    // the tests, which use the same buttons and dialogs. So the linker puts one
    // into every program. https://github.com/tauri-apps/tauri/issues/13419
    let windows = tauri_build::WindowsAttributes::new_without_app_manifest();
    tauri_build::try_build(tauri_build::Attributes::new().windows_attributes(windows))
        .expect("the build could not be prepared");
    let folder = std::env::var("CARGO_MANIFEST_DIR").expect("cargo names the folder");
    println!("cargo:rerun-if-changed=windows.manifest");
    println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
    println!("cargo:rustc-link-arg=/MANIFESTINPUT:{folder}\\windows.manifest");
}
