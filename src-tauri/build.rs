use std::{env, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-env-changed=COLUMNIA_UPDATER_ENDPOINT");
    println!("cargo:rerun-if-env-changed=COLUMNIA_TEST_HARNESS_MANIFEST");
    println!("cargo:rerun-if-changed=test-harness.manifest");
    // tauri-build embeds the icon but does not watch it: a new one kept the old resource.
    println!("cargo:rerun-if-changed=icons/icon.ico");

    let uses_windows_msvc = env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
        && env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc");
    let test_manifest_requested = env::var_os("COLUMNIA_TEST_HARNESS_MANIFEST").is_some();
    if uses_windows_msvc && test_manifest_requested {
        let manifest = PathBuf::from(
            env::var_os("CARGO_MANIFEST_DIR")
                .expect("Cargo define el directorio del manifiesto del paquete"),
        )
        .join("test-harness.manifest");
        println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg=/MANIFESTINPUT:{}", manifest.display());
        // tauri-build 2.8 also links its resource, with the app manifest, into
        // the test binary; two manifests do not link (CVT1100).
        let attributes = tauri_build::Attributes::new()
            .windows_attributes(tauri_build::WindowsAttributes::new_without_app_manifest());
        tauri_build::try_build(attributes)
            .expect("tauri-build debe preparar el binario de pruebas");
        return;
    }

    tauri_build::build()
}
