<p align="center"><img src="docs/images/icon.png" width="160" alt="PartyUp icon"></p>

# PartyUp Manager

**Gets Titanfall 2 ready for Northstar and PartyUp, and starts it.** One Windows app that installs and updates Northstar, PartyUp and your mods, shows who's playing where, and joins servers with your party.

**[⬇ Download Manager 0.3.0](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/manager-0.3.0)** · [Website](https://zerofoxtrotalpha.github.io/PartyUp-TF2/) · [Changelog](installer/CHANGELOG.md) · [Wiki](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/wiki) · [Report a bug](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/issues)

> **You're on `manager-stable`, which has the PartyUp Manager's stable releases.** New builds are tested on [`manager-testing`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/manager-testing). For PartyUp itself, see [`main`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/main).

## What's in it

**Play** is always at the bottom left. It starts Steam and the EA app if they're closed, then Titanfall 2 with Northstar. The manager never installs Steam, the EA app or the game.

**Home** shows what's installed and updates it in one click, and who's online. While you play, it shows where you are and who's in your party.

![Home](docs/images/manager/home.jpg)

**Servers** lists what's being played on Northstar right now and the mods each server needs. **Join** gets the ones you're missing. With PartyUp 1.7 it works while the game is open, and your party follows.

![Servers](docs/images/manager/servers.jpg)

**Mods** has your mods, and Thunderstore's Northstar mods to browse and install, for the game folder or an r2modman / Thunderstore Mod Manager profile.

![Mods](docs/images/manager/mods.jpg)

**Versions** has your PartyUp channel, and every release with what's new in it.

![Versions](docs/images/manager/versions.jpg)

**Network** checks that this PC can host and join private matches.

![Network](docs/images/manager/network.jpg)

**Tools** has the game's folders, Northstar on its own, installing from a zip file, going back to the previous version, manager updates and uninstall.

![Tools](docs/images/manager/tools.jpg)

**Labs & Bug Reports** makes a bug report file with your logs, mod list and versions.

Installs keep a backup of the version you had and put it back if anything fails. The manager finds Titanfall 2 in Steam, the EA app or Origin, and keeps itself up to date.

## New in 0.3.0

Since 0.2.1, the last stable version:

- **A new window,** with progress for every download and pop-up notices.
- **Servers,** with search and filters, and **Join** with your party.
- **Mods from Thunderstore:** browse, install, update, switch on or off, and remove.
- **Home** shows who's online, where you are, and which mod is to blame if the game's menus don't load.
- **Playing With:** the game folder or an r2modman / Thunderstore Mod Manager profile.
- **Safer updates:** it waits until the game has closed, and you keep the version you had if anything goes wrong.
- **Fixed:** r2modman and Thunderstore Mod Manager profiles weren't found or launched properly.

Every change is in the [changelog](installer/CHANGELOG.md).

## Install

1. Download `PartyUp-Manager-0.3.0.exe` from [Manager 0.3.0](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/manager-0.3.0) and run it.
2. If Windows says *"Windows protected your PC"*, click **More info → Run anyway**. The program isn't code-signed; its source is in [`installer/`](installer/).
3. If you have an older manager, **Update** on Home gets this version.
4. To try testing builds, pick **Tools → Manager Updates → Testing**. The same switch takes you back to Stable.

**In testing: [Manager 0.4.0-testing.1](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/manager-0.4.0-testing.1).** It installs itself, always shows the one next step, checks and repairs everything with one button, and has an Uninstall page. It also runs on Linux, the Steam Deck and the Steam Machine, starts the game through Steam, and has mod profiles, mods from GitHub and GitLab, launch options and the official game. Nobody has used it on a real Steam Deck yet, so testers are welcome.

What your PC needs, also for split screen in 1.8.0, is in [PartyUp's README](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2#what-your-pc-needs).

## How it compares

These are the ways to install Northstar and its mods. All of them install and update Northstar, and get mods from Thunderstore.

| | PartyUp Manager 0.3.0 | FlightCore 3.2.2 | VTOL 3.0.7 | Viper 1.13.0 | r2modman 3.2.22 | Papa 4.1.0 |
|---|---|---|---|---|---|---|
| **Can install PartyUp** | ✓ Yes | No, it refuses mods with a plugin | Not tested | Not tested | Only its menus. It leaves out the plugin | Not tested |
| **Server list with Join** | ✓ Yes | No, only how many are playing | No | No, only how many are playing | No | No |
| **Starts Northstar** | ✓ Yes | ✓ Yes | ✓ Yes | ✓ Yes | ✓ Yes | ✓ Yes |
| **Starts the official game** | No | No | ✓ Yes | ✓ Yes | ✓ Yes | ✓ Yes, on Steam |
| **Mod profiles** | Uses r2modman's | ✓ Yes | ✓ Yes | No | ✓ Yes | ✓ Yes |
| **Mods from GitHub or GitLab** | No | No | ✓ Yes | No | No | No |
| **Launch options** | No | No | ✓ Yes | ✓ Yes | ✓ Yes | ✓ Yes |
| **Dedicated server tools** | No | No | ✓ Yes | No | No | No |
| **Linux** | No | ✓ Yes | No | ✓ Yes | ✓ Yes | ✓ Yes |
| **Other games** | No | No | No | No | ✓ Yes | No |
| **Newest version from** | December 2026 | May 2026 | November 2025 | April 2025 | December 2026 | March 2025 |

Checked on December 25, 2026, from [Northstar's comparison of installers](https://docs.northstar.tf/Wiki/installing-northstar/northstar-installers/), [its FAQ](https://docs.northstar.tf/Wiki/faq/), [its website](https://northstar.tf/), each project's page, and the code of Ion and the managers. Everything compared, Ion included, is on the [website](https://zerofoxtrotalpha.github.io/PartyUp-TF2/#compare).

## Release channels

PartyUp has two things that ship separately, each with its own branches and releases: **the mod**, and **the PartyUp Manager** (the Windows app that installs and updates it).

| Branch | What it is | Current release |
|---|---|---|
| [`main`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/main) | **Stable.** For everyone; the only channel on Thunderstore | [1.7.0](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/1.7.0) |
| [`beta`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/beta) | **Beta.** Should work, but isn't stable yet and may have bugs | 1.7.0, the same as stable until the next test build |
| [`alpha`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/alpha) | **Alpha.** Less aggressive test branch: newer features, lightly tested | 1.7.0, the same as stable until the next test build |
| [`labs`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/labs) | **Labs.** Experiments and playtests. May not work at all | [1.8.0-labs.1](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/1.8.0-labs.1), in testing |
| [`manager-stable`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/manager-stable) | **Manager, stable.** Released PartyUp Manager versions | [Manager 0.3.0](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/manager-0.3.0) |
| [`manager-testing`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/manager-testing) | **Manager, testing.** Unstable or experimental manager builds | [Manager 0.4.0-testing.1](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/manager-0.4.0-testing.1), in testing |

Pick your mod channel in the PartyUp Manager (Versions → PartyUp Channel). Beta, Alpha and Labs show up there while they have a test build that's newer than stable. The manager updates itself from manager releases only; **Tools → Manager Updates** switches between Stable and Testing. Tags, file names and how work moves between branches: **[docs/branches.md](docs/branches.md)**.

## Building from source

Everything cross-compiles from Linux with Rust and mingw-w64 (`rustup target add x86_64-pc-windows-gnu`).

| Folder | What's in it |
|---|---|
| [`plugin/`](plugin/) | The plugin and helper (Rust, built on [rrplug](https://crates.io/crates/rrplug)). See [`plugin/BUILD.md`](plugin/BUILD.md). `src/lib.rs` is the plugin; `src/bin/PartyUpSteam.rs` is the helper; `src/party.rs` and `src/steam.rs` hold the party logic and the Steam bindings; `src/voice.rs` and `src/audio.rs` are voice chat; `src/mods.rs` gets mods for Sync and Join; `src/window.rs` and `src/output.rs` are Borderless and Audio Output. |
| [`package/`](package/) | The Thunderstore package: manifest, icon, README, changelog and the Squirrel mod. The Invite Friends screen is `ui/partyup_invite.nut` plus `resource/ui/menus/partyup_invite.menu`. |
| [`installer/`](installer/) | The PartyUp Manager (Rust, eframe). Released separately from the mod; see [`installer/CHANGELOG.md`](installer/CHANGELOG.md). |

**Size:**

| Part | Lines | Characters |
|---|---:|---:|
| PartyUp Manager | 8,562 | 388,049 |
| Game scripts | 8,211 | 266,586 |
| Menu layouts | 6,804 | 127,080 |
| Plugin and Steam helper | 6,588 | 269,420 |
| **Total** | **30,165** | **1,051,135** |

Counted in version 1.7.0, with blank lines and comments. Without blank lines it's 27,876. Two scripts aren't counted, because they take the place of files from Northstar and the game. Documentation, fonts and lock files aren't either.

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

PartyUp and the PartyUp Manager are designed, built and maintained by **David Vernon** ([ZeroFoxtrotAlpha](https://github.com/ZeroFoxtrotAlpha)). Development is AI-assisted, given the size of the project.

MIT License, © 2026 David Vernon. See [LICENSE](LICENSE).

`package/mods/ZeroFoxtrotAlpha.PartyUp/mod/scripts/vscripts/ui/menu_lobby.nut` is a modified copy of Northstar.Client's lobby menu (MIT, R2Northstar). The PartyUp Manager uses the fonts [Barlow](https://github.com/jpt/barlow) and [Chakra Petch](https://github.com/cadsondemak/Chakra-Petch) (SIL Open Font License) and icons from [Lucide](https://lucide.dev) (ISC); licenses are in `installer/assets/`. Built with [rrplug](https://crates.io/crates/rrplug) and Valve's Steamworks SDK. Not affiliated with Respawn, EA, Valve or the Northstar team.
