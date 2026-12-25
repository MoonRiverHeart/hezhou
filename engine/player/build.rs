fn main() {
    // The ELF loader runs before main(), so runtime environment changes cannot
    // resolve libmonosgen. Restrict this to the application, never the builder.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux") {
        println!("cargo:rustc-link-arg-bin=hezhou-player=-Wl,-rpath,$ORIGIN/runtime/mono/lib:$ORIGIN/runtime");
        // Ubuntu 22.04 Mono needs the C++ exception runtime before main().
        if std::env::var_os("CARGO_FEATURE_MONO_HOST").is_some() {
            println!("cargo:rustc-link-arg-bin=hezhou-player=-Wl,--push-state,--no-as-needed,-lstdc++,--pop-state");
        }
    }
    println!("cargo:rerun-if-changed=build.rs");
}
