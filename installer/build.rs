fn main() {
    // Windows manifest: modern dialog buttons (common controls v6) and DPI awareness.
    embed_resource::compile("setup.rc", embed_resource::NONE).manifest_optional().unwrap();
    println!("cargo:rerun-if-changed=PartyUp.zip");
}
