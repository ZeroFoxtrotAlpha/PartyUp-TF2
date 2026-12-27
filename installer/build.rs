use std::path::Path;

fn main() {
    println!("cargo:rerun-if-changed=icon.ico");
    println!("cargo:rerun-if-changed=setup.manifest");
    println!("cargo:rerun-if-changed=CHANGELOG.md");
    // The changelog's first heading is the release's tag. Updates go by the version, so it has to be the same.
    let log = std::fs::read_to_string("CHANGELOG.md").unwrap();
    let tag = log.lines().find_map(|l| l.strip_prefix("## ")).unwrap_or_default().trim();
    assert_eq!(tag, std::env::var("CARGO_PKG_VERSION").unwrap(), "CHANGELOG.md and Cargo.toml have different versions");
    // Windows only: the manifest (modern dialogs, sharp text on every monitor), the icon, and the
    // name and version Windows shows in Properties and Task Manager.
    if std::env::var("CARGO_CFG_WINDOWS").is_ok() {
        let here = std::env::var("CARGO_MANIFEST_DIR").unwrap();
        let file = |name: &str| Path::new(&here).join(name).display().to_string().replace('\\', "\\\\");
        let version = std::env::var("CARGO_PKG_VERSION").unwrap();
        // 0.3.0-testing.1 is 0,3,0,1.
        let mut n: Vec<u16> = version.split(['.', '-']).filter_map(|p| p.parse().ok()).collect();
        n.resize(4, 0);
        let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
        let manifest = std::fs::read_to_string(Path::new(&here).join("setup.manifest")).unwrap();
        let mine = manifest.replacen("0.0.0.0", &format!("{}.{}.{}.{}", n[0], n[1], n[2], n[3]), 1);
        assert_ne!(mine, manifest, "no place for the version in setup.manifest");
        std::fs::write(out.join("manager.manifest"), mine).unwrap();
        let rc = format!(
            r#"1 24 "{manifest}"
1 ICON "{icon}"
1 VERSIONINFO
FILEVERSION {a},{b},{c},{d}
PRODUCTVERSION {a},{b},{c},{d}
FILEOS 0x40004
FILETYPE 0x1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "FileDescription", "PartyUp Manager"
      VALUE "ProductName", "PartyUp Manager"
      VALUE "CompanyName", "ZeroFoxtrotAlpha"
      VALUE "FileVersion", "{version}"
      VALUE "ProductVersion", "{version}"
      VALUE "OriginalFilename", "PartyUp-Manager.exe"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#,
            manifest = out.join("manager.manifest").display().to_string().replace('\\', "\\\\"),
            icon = file("icon.ico"),
            a = n[0],
            b = n[1],
            c = n[2],
            d = n[3],
        );
        let rc_file = out.join("manager.rc");
        std::fs::write(&rc_file, rc).unwrap();
        embed_resource::compile(&rc_file, embed_resource::NONE).manifest_optional().unwrap();
    }
}
