//! Packs PartyUp's own scripts and pages into the plugin, so it can put back one that got damaged
//! (src/files.rs).

use std::path::Path;

fn add(root: &Path, dir: &Path, out: &mut Vec<u8>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            add(root, &path, out);
            continue;
        }
        let name = path.strip_prefix(root).unwrap().to_str().unwrap().replace('\\', "/");
        let data = std::fs::read(&path).unwrap();
        for part in [name.as_bytes(), &data] {
            out.extend_from_slice(&(part.len() as u32).to_le_bytes());
            out.extend_from_slice(part);
        }
    }
}

fn main() {
    let root = Path::new("../package/mods");
    println!("cargo:rerun-if-changed=../package/mods");
    println!("cargo:rerun-if-changed=build.rs");
    let mut all = Vec::new();
    add(root, root, &mut all);
    let to = Path::new(&std::env::var("OUT_DIR").unwrap()).join("files.bin");
    std::fs::write(to, miniz_oxide::deflate::compress_to_vec(&all, 9)).unwrap();
}
