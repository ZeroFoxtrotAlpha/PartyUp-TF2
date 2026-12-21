fn main() {
    // Windows manifest: modern controls and DPI awareness, plus the icon.
    embed_resource::compile("setup.rc", embed_resource::NONE).manifest_optional().unwrap();
}
