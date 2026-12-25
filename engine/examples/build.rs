fn main() {
    // Ubuntu 22.04's Mono uses C++ exception symbols without declaring a
    // dependency on libstdc++. Keep it even when Rust has no direct references.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux")
        && std::env::var_os("CARGO_FEATURE_MONO").is_some()
    {
        println!("cargo:rustc-link-arg=-Wl,--push-state,--no-as-needed,-lstdc++,--pop-state");
    }
    #[cfg(target_os = "windows")]
    {
        println!("cargo:rustc-link-lib=shell32");
    }
}
