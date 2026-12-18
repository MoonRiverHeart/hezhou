fn main() {
    // The ELF loader runs before main(), so runtime environment changes cannot
    // resolve libmonosgen. Restrict this to the application, never the builder.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux") {
        println!("cargo:rustc-link-arg-bin=hezhou-player=-Wl,-rpath,$ORIGIN/runtime/mono/lib:$ORIGIN/runtime");
    }
    println!("cargo:rerun-if-changed=build.rs");
}
