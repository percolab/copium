fn main() {
    let hash = std::env::var("COPIUM_BUILD_HASH").unwrap_or_else(|_| "dev".into());
    println!("cargo:rustc-env=COPIUM_BUILD_HASH={hash}");
    pyo3_build_config::use_pyo3_cfgs();
    emit_python_dll_name();
    pyo3_build_config::add_extension_module_link_args();
}

fn emit_python_dll_name() {
    println!("cargo:rustc-check-cfg=cfg(python_dll, values(any()))");

    let is_windows_target =
        std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|target| target == "windows");
    if !is_windows_target {
        return;
    }

    if let Some(name) = pyo3_build_config::get().lib_name() {
        println!("cargo:rustc-cfg=python_dll=\"{name}\"");
    }
}
