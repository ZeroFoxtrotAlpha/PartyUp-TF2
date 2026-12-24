use std::path::Path;

fn main() {
    println!("cargo:rerun-if-changed=icon.ico");
    println!("cargo:rerun-if-changed=setup.manifest");
    // Windows only: the manifest (modern dialogs, sharp text on every monitor), the icon, and the
    // name and version Windows shows in Properties and Task Manager.
    if std::env::var("CARGO_CFG_WINDOWS").is_ok() {
        let here = std::env::var("CARGO_MANIFEST_DIR").unwrap();
        let file = |name: &str| Path::new(&here).join(name).display().to_string().replace('\\', "\\\\");
        let version = std::env::var("CARGO_PKG_VERSION").unwrap();
        // 0.3.0-testing.1 is 0,3,0,1.
        let mut n: Vec<u16> = version.split(['.', '-']).filter_map(|p| p.parse().ok()).collect();
        n.resize(4, 0);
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
            manifest = file("setup.manifest"),
            icon = file("icon.ico"),
            a = n[0],
            b = n[1],
            c = n[2],
            d = n[3],
        );
        let out = Path::new(&std::env::var("OUT_DIR").unwrap()).join("manager.rc");
        std::fs::write(&out, rc).unwrap();
        embed_resource::compile(&out, embed_resource::NONE).manifest_optional().unwrap();
    }
}
