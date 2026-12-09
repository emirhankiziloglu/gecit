fn main() {
    println!("cargo:rerun-if-changed=assets/gecit.rc");
    println!("cargo:rerun-if-changed=assets/gecit.ico");
    println!("cargo:rerun-if-changed=assets/gecit.manifest");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_resource::compile("assets/gecit.rc", embed_resource::NONE);
    }
}
