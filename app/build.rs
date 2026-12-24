//! The icon and the name that Windows shows for the file, and what it has to know about the app.

fn main() {
    println!("cargo:rerun-if-changed=icons");
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|system| system == "windows") {
        let mut about = winresource::WindowsResource::new();
        about
            .set_manifest_file("icons/app.manifest")
            .set_icon("icons/icon.ico")
            .set("ProductName", "Waveline")
            .set("FileDescription", "Waveline")
            .set("LegalCopyright", "Saake, MIT License");
        about.compile().expect("the icon goes into the app");
    }
}
