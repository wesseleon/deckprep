fn main() {
    // macOS: the native Settings window, toolbar, SF Symbols and Apple Intelligence (Swift, in native/).
    // swift-rs is a build dependency only on macOS, which is also the only place the app is built for macOS.
    #[cfg(target_os = "macos")]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        swift_rs::SwiftLinker::new("13.0").with_package("DeckprepNative", "./native/").link();
        // Xcode 27's SwiftPM writes to Products/<Configuration>, which swift-rs doesn't search.
        let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("swift-rs/DeckprepNative/out/Products");
        for conf in ["Debug", "Release"] {
            println!("cargo:rustc-link-search=native={}", out.join(conf).display());
        }
        println!("cargo:rerun-if-changed=native/Sources");
        // The Swift runtime (Concurrency and the rest) ships with macOS, in /usr/lib/swift.
        println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib/swift");
    }
    tauri_build::build()
}
