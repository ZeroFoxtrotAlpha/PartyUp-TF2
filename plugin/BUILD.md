# Building PartyUp.dll

Needs Rust (stable) with the Windows GNU target and MinGW-w64.

    rustup target add x86_64-pc-windows-gnu
    # Ubuntu/WSL: sudo apt install mingw-w64
    cargo build --release --target x86_64-pc-windows-gnu

Output: target/x86_64-pc-windows-gnu/release/PartyUp.dll -> copy to the package's plugins/ folder.
steam_api64.dll comes from the Steamworks SDK (redistributable_bin/win64) -> package bin/ folder.
