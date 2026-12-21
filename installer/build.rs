fn main() {
    // Windows manifest: modern dialogs (common controls v6) and DPI awareness, plus the icon.
    embed_resource::compile("setup.rc", embed_resource::NONE).manifest_optional().unwrap();

    // Version label shown in the window, e.g. "1.1.1-beta" (label.txt).
    let label = std::fs::read_to_string("label.txt").unwrap_or_default();
    println!("cargo:rustc-env=PARTYUP_LABEL={}", label.trim());
    println!("cargo:rerun-if-changed=label.txt");
    println!("cargo:rerun-if-changed=PartyUp.zip");
}
