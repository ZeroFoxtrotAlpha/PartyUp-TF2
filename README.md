<p align="center"><img src="docs/images/icon.png" width="160" alt="PartyUp icon"></p>

# PartyUp Manager

**Gets Titanfall 2 ready for Northstar and PartyUp, and starts it.** One Windows app that installs and updates Northstar, PartyUp and your mods, shows who's playing where, and joins servers with your party.

**[⬇ Download Manager 0.2.1 (stable)](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/manager-0.2.1)** · [Manager 0.3.0-testing.5](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/manager-0.3.0-testing.5) · [Changelog](installer/CHANGELOG.md) · [Wiki](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/wiki) · [Report a bug](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/issues)

> **You're on `manager-testing`, for unstable or experimental manager builds.** The pictures below are 0.3.0 (testing). The stable manager is on [`manager-stable`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/manager-stable). For PartyUp itself, see [`main`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/main).

## What's in it

**Play** is always at the bottom left. It starts Steam and the EA app if they're closed, then Titanfall 2 with Northstar. The manager never installs Steam, the EA app or the game.

**Home** shows what's installed and updates it in one click, and who's online. While you play, it shows where you are and who's in your party.

![Home](docs/images/manager/home.jpg)

**Servers** lists what's being played on Northstar right now and the mods each server needs. **Join** gets the ones you're missing. With PartyUp 1.7, it also works while the game is open, and your party follows.

![Servers](docs/images/manager/servers.jpg)

**Mods** has your mods, and Thunderstore's Northstar mods to browse and install, for the game folder or an r2modman / Thunderstore Mod Manager profile.

![Mods](docs/images/manager/mods.jpg)

**Versions** has your PartyUp channel (Stable, Beta, Alpha or Labs), and every release with what's new in it.

![Versions](docs/images/manager/versions.jpg)

**Network** checks that this PC can host and join private matches.

![Network](docs/images/manager/network.jpg)

**Tools** has the game's folders, Northstar on its own, installing from a zip file, going back to the previous version, manager updates and uninstall.

![Tools](docs/images/manager/tools.jpg)

**Labs & Bug Reports** makes a bug report file with your logs, mod list and versions.

Installs keep a backup of the version you had and put it back if anything fails. The manager finds Titanfall 2 in Steam, the EA app or Origin, and keeps itself up to date.

## Install

1. Download `PartyUp-Manager-0.2.1.exe` from [Manager 0.2.1](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/manager-0.2.1) and run it.
2. If Windows says *"Windows protected your PC"*, click **More info → Run anyway**. The program isn't code-signed; its source is in [`installer/`](installer/).
3. To try the testing version, pick **Tools → Manager Updates → Testing**, or download [0.3.0-testing.5](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/manager-0.3.0-testing.5). The same switch takes you back to Stable.

## Release channels

PartyUp has two things that ship separately, each with its own branches and releases: **the mod**, and **the PartyUp Manager** (the Windows app that installs and updates it).

| Branch | What it is | Current release |
|---|---|---|
| [`main`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/main) | **Stable.** For everyone; the only channel on Thunderstore | [1.6.1](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/1.6.1) |
| [`beta`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/beta) | **Beta.** Should work, but isn't stable yet and may have bugs | [1.6.2-beta.1](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/1.6.2-beta.1) |
| [`alpha`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/alpha) | **Alpha.** Less aggressive test branch: newer features, lightly tested | [1.6.2-alpha.1](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/1.6.2-alpha.1) |
| [`labs`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/labs) | **Labs.** Experiments and invited playtests. May not work at all | [1.7.0-labs.4](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/1.7.0-labs.4) |
| [`manager-stable`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/manager-stable) | **Manager, stable.** Released PartyUp Manager versions | [Manager 0.2.1](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/manager-0.2.1) |
| [`manager-testing`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/manager-testing) | **Manager, testing.** Unstable or experimental manager builds | [Manager 0.3.0-testing.5](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/manager-0.3.0-testing.5) |

Pick your mod channel in the PartyUp Manager (Versions → PartyUp Channel). The manager updates itself from manager releases only; **Tools → Manager Updates** switches between Stable and Testing. Tags, file names and how work moves between branches: **[docs/branches.md](docs/branches.md)**.

## Building from source

Everything cross-compiles from Linux with Rust and mingw-w64 (`rustup target add x86_64-pc-windows-gnu`).

| Folder | What's in it |
|---|---|
| [`plugin/`](plugin/) | The plugin and helper (Rust, built on [rrplug](https://crates.io/crates/rrplug)). See [`plugin/BUILD.md`](plugin/BUILD.md). `src/lib.rs` is the plugin; `src/bin/PartyUpSteam.rs` is the helper; `src/party.rs` and `src/steam.rs` hold the party logic and the Steam bindings. |
| [`package/`](package/) | The Thunderstore package: manifest, icon, README, changelog and the Squirrel mod. The Invite Friends screen is `ui/partyup_invite.nut` plus `resource/ui/menus/partyup_invite.menu`. |
| [`installer/`](installer/) | The PartyUp Manager (Rust, eframe). Released separately from the mod; see [`installer/CHANGELOG.md`](installer/CHANGELOG.md). |

**Package:**
1. Build: `cargo build --release --target x86_64-pc-windows-gnu` in `plugin/`.
2. Copy `PartyUp.dll` to `package/plugins/`, and `PartyUpSteam.exe` to `package/bin/`.
3. Put `steam_api64.dll` from the Steamworks SDK (`redistributable_bin/win64`) in `package/bin/`.
4. Zip the *contents* of `package/`, so that `manifest.json` sits at the top level of the zip.

**Manager:** run `cargo build --release --target x86_64-pc-windows-gnu` in `installer/` and rename the exe to `PartyUp-Manager-<version>.exe`. It downloads releases from GitHub; only its fonts, icons and the small join script ([`installer/join-mod/`](installer/join-mod/)) are built in. `cargo test` runs its tests, and `cargo run` opens the window on Linux with a test folder instead of a real PC (see `installer/src/sys.rs`).

For scripts, the installer also takes `PartyUp-Manager.exe /install | /update | /uninstall [/path "<Titanfall 2 folder>"] [/beta] [/quiet]`. `/update` installs the newest GitHub release (`/beta` or `/alpha` includes pre-releases). `/quiet` shows no windows, and the exit code is 0 on success.

**Release:**
1. Raise the version in `package/manifest.json`, `mod.json`, and both `Cargo.toml` files.
2. Add a `CHANGELOG.md` entry.
3. Upload the zip to Thunderstore under team `zerofoxtrotalpha`.
4. Attach the zip to a GitHub release targeting the matching branch (see [docs/branches.md](docs/branches.md)). Manager releases are separate: tag `manager-<version>` and attach `PartyUp-Manager-<version>.exe`.

## Credits and license

MIT License, © 2026 David Vernon. See [LICENSE](LICENSE).

`package/mods/ZeroFoxtrotAlpha.PartyUp/mod/scripts/vscripts/ui/menu_lobby.nut` is a modified copy of Northstar.Client's lobby menu (MIT, R2Northstar). The PartyUp Manager uses the fonts [Barlow](https://github.com/jpt/barlow) and [Chakra Petch](https://github.com/cadsondemak/Chakra-Petch) (SIL Open Font License) and icons from [Lucide](https://lucide.dev) (ISC); licenses are in `installer/assets/`. Built with [rrplug](https://crates.io/crates/rrplug) and Valve's Steamworks SDK. Not affiliated with Respawn, EA, Valve or the Northstar team.
