fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rerun-if-changed=Info.plist");
        println!("cargo:rustc-link-arg=-Wl,-sectcreate,__TEXT,__info_plist,Info.plist");
    } else if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=assets/luma.ico");
        winresource::WindowsResource::new()
            .set_icon("assets/luma.ico")
            .set("FileDescription", "Luma")
            .set("ProductName", "Luma")
            .compile()
            .expect("Windows resource compiler failed");
    }
}
