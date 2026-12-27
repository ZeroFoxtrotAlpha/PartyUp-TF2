# Building PartyUp.dll

Needs Rust (stable) with the Windows GNU target, MinGW-w64 and CMake (for the Opus codec, which is built and linked in).

    rustup target add x86_64-pc-windows-gnu
    # Ubuntu/WSL: sudo apt install mingw-w64 cmake
    python tools/build.py <folder> partyup

steam_api64.dll comes from the Steamworks SDK (redistributable_bin/win64) -> package bin/ folder.
The script builds PartyUp.dll and PartyUpSteam.exe, puts them in the package and zips it.
While you're working on it, cargo build --release --target x86_64-pc-windows-gnu in plugin/ is enough.
