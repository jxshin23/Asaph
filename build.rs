fn main() {
    println!("cargo:rerun-if-changed=release/icon.ico");
    println!("cargo:rerun-if-changed=app.rc");
    // Winamp's classic skin, when it has been put next to the built-in one, fills in the windows
    // a user's skin leaves out.
    println!("cargo:rustc-check-cfg=cfg(classic_base)");
    println!("cargo:rerun-if-changed=assets/mini");
    if std::path::Path::new("assets/mini/base.wsz").exists() {
        println!("cargo:rustc-cfg=classic_base");
    }
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_resource::compile("app.rc", embed_resource::NONE)
            .manifest_optional()
            .unwrap();
    }
}
