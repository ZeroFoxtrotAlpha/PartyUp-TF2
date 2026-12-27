<p align="center"><img src="docs/images/icon.png" width="160" alt="PartyUp icon"></p>

# PartyUp Manager

**Gets Titanfall 2 ready for Northstar and PartyUp, and starts it.** One app for Windows and Linux that installs and updates Northstar, PartyUp and your mods, shows who's playing where, and joins servers with your party.

**[⬇ This test version: Manager 0.4.0-testing.1](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/manager-0.4.0-testing.1)** · [The stable version](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/manager-0.3.0) · [Website](https://zerofoxtrotalpha.github.io/PartyUp-TF2/) · [Changelog](installer/CHANGELOG.md) · [Wiki](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/wiki) · [Report a bug](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/issues)

> **You're on `manager-testing`, for unstable or experimental manager builds.** Right now it has [Manager 0.4.0-testing.1](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/manager-0.4.0-testing.1), which passes every test on one PC, but nobody has used it on a real Steam Deck yet. The newest stable version is [Manager 0.3.0](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/manager-0.3.0) on [`manager-stable`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/manager-stable). For PartyUp itself, see [`main`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/main) and, for testing, [`labs`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/labs).

## What's in it

**Play** is always at the bottom left. It starts Steam and the EA app if they're closed, then Titanfall 2 with Northstar, through Steam, so you have its overlay. The arrow next to it has **Official Game**, which is the game without Northstar. The manager never installs Steam, the EA app or the game.

**Home** always shows the one thing to do next, from a new PC to being in the game. It updates everything in one click, and shows who's online. While you play, it shows where you are and who's in your party.

![Home](docs/images/manager/home.jpg)

**Servers** lists what's being played on Northstar right now and the mods each server needs. **Join** gets the ones you're missing. With PartyUp it works while the game is open, and your party follows.

![Servers](docs/images/manager/servers.jpg)

**Mods** has your mods, and Thunderstore's Northstar mods to browse and install. Profiles are named lists of which mods are on. Mods can also come from a file, GitHub or GitLab, and you can move in from r2modman or the Thunderstore Mod Manager.

![Mods](docs/images/manager/mods.jpg)

**Versions** has your PartyUp channel, every release with what's new in it, and every version of Northstar.

![Versions](docs/images/manager/versions.jpg)

**Network** checks that this PC can host and join private matches.

![Network](docs/images/manager/network.jpg)

**Tools** has Fix Problems, the PC Check, launch options, controller layouts, the game's folders, going back to the previous version, manager updates and uninstall.

![Tools](docs/images/manager/tools.jpg)

**Labs & Bug Reports** makes a bug report file with your logs, mod list and versions.

Installs keep a backup of the version you had and put it back if anything fails. The manager finds Titanfall 2 in Steam, the EA app or Origin, and keeps itself up to date.

## New in 0.4.0

Since 0.3.0, the stable version:

- **It installs itself.** Open the download once, and the manager is in your Start menu like any other program. No admin rights.
- **One next step** on Home, with one button, until you're in the game.
- **Fix Problems** checks everything and repairs what's broken.
- **PC Check** says how many players split screen can take on your PC. Nothing is sent anywhere. The numbers are under [What your PC needs](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/labs#what-your-pc-needs).
- **Uninstall** shows what goes and what stays: only PartyUp, or everything until Titanfall 2 is back to normal.
- **Linux, the Steam Deck and the Steam Machine:** one command sets everything up, and then you play from Game Mode.
- **Play goes through Steam,** so its overlay works.
- **Mod profiles,** mods from a file, GitHub or GitLab, launch options, controller layouts, and the official game.
- **Controllers and touch** work on every page.

Every change is in the [changelog](installer/CHANGELOG.md).

**What still needs real testers:** a Linux PC, a Steam Deck, a Steam Machine or a handheld with Windows, and PCs with other drives, accounts and mods than ours. What works where is in [docs/platforms.md](docs/platforms.md). [Tell us how it went](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/issues).

## Install

**On Windows:**

1. If you have a manager, set **Tools → Manager Updates** to **Testing** and click **Update** on Home. If not, download `PartyUp-Manager-0.4.0-testing.1.exe` from [Manager 0.4.0-testing.1](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/manager-0.4.0-testing.1) and run it.
2. If Windows says *"Windows protected your PC"*, click **More info → Run anyway**. The program isn't code-signed; its source is in [`installer/`](installer/).
3. To get the PartyUp that goes with it, set **Versions → PartyUp Channel** to **Labs**.

**On Linux and the Steam Deck,** run this in a terminal. On a Steam Deck, switch to Desktop Mode first; there it's called Konsole:

```
curl -fsSL https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/download/manager-0.4.0-testing.1/install-testing.sh | sh
```

It asks for no password and only changes things in your home folder. After that, Titanfall 2's own Play button in Steam starts Northstar with PartyUp. The AppImage from the release works on its own, too.

**To go back to the stable version,** set **Tools → Manager Updates** to **Stable**. On Linux there's no stable version yet: run the command again with `| sh -s -- --uninstall` to take everything out.

## How it compares

These are the ways to install Northstar and its mods. All of them install and update Northstar, and get mods from Thunderstore.

| | PartyUp Manager 0.4.0 | FlightCore 3.2.2 | VTOL 3.0.7 | Viper 1.13.0 | r2modman 3.2.22 | Papa 4.1.0 |
|---|---|---|---|---|---|---|
| **Can install PartyUp** | ✓ Yes | No, it refuses mods with a plugin | Not tested | Not tested | Only its menus. It leaves out the plugin | Not tested |
| **Server list with Join** | ✓ Yes | No, only how many are playing | No | No, only how many are playing | No | No |
| **Starts Northstar** | ✓ Yes | ✓ Yes | ✓ Yes | ✓ Yes | ✓ Yes | ✓ Yes |
| **Starts the official game** | ✓ Yes | No | ✓ Yes | ✓ Yes | ✓ Yes | ✓ Yes, on Steam |
| **Mod profiles** | ✓ Yes | ✓ Yes | ✓ Yes | No | ✓ Yes | ✓ Yes |
| **Mods from GitHub or GitLab** | ✓ Yes | No | ✓ Yes | No | No | No |
| **Launch options** | ✓ Yes | No | ✓ Yes | ✓ Yes | ✓ Yes | ✓ Yes |
| **Dedicated server tools** | No | No | ✓ Yes | No | No | No |
| **Linux** | ✓ Yes, in testing | ✓ Yes | No | ✓ Yes | ✓ Yes | ✓ Yes |
| **Other games** | No | No | No | No | ✓ Yes | No |
| **Newest version from** | December 2026 | May 2026 | November 2025 | April 2025 | December 2026 | March 2025 |

Checked on December 25, 2026, from [Northstar's comparison of installers](https://docs.northstar.tf/Wiki/installing-northstar/northstar-installers/), [its FAQ](https://docs.northstar.tf/Wiki/faq/), [its website](https://northstar.tf/), each project's page, and the code of Ion and the managers. Everything compared, Ion included, is on the [website](https://zerofoxtrotalpha.github.io/PartyUp-TF2/#compare).

## Release channels

PartyUp has two things that ship separately, each with its own branches and releases: **the mod**, and **the PartyUp Manager** (the app that installs and updates it).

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

Everything cross-compiles from Linux with Rust, mingw-w64 and CMake (`rustup target add x86_64-pc-windows-gnu`).

| Folder | What's in it |
|---|---|
| [`plugin/`](plugin/) | The plugin and helper (Rust, built on [rrplug](https://crates.io/crates/rrplug)). See [`plugin/BUILD.md`](plugin/BUILD.md). `src/lib.rs` is the plugin; `src/bin/PartyUpSteam.rs` is the helper; `src/party.rs` and `src/steam.rs` hold the party logic and the Steam bindings; `src/voice.rs` and `src/audio.rs` are voice chat; `src/mods.rs` gets mods for Sync and Join; `src/window.rs` and `src/output.rs` are Borderless and Audio Output. |
| [`package/`](package/) | The Thunderstore package: manifest, icon, README, changelog, PartyUp's Squirrel mod and its Frontier Defense, which is a mod of its own. The menu layouts are made by [`tools/pages.py`](tools/pages.py). The Invite Friends screen is `ui/partyup_invite.nut` plus `resource/ui/menus/partyup_invite.menu`. |
| [`installer/`](installer/) | The PartyUp Manager (Rust, eframe). Released separately from the mod; see [`installer/CHANGELOG.md`](installer/CHANGELOG.md). |

**Size:**

| Part | Lines | Characters |
|---|---:|---:|
| PartyUp Manager | 18,266 | 821,896 |
| Game scripts | 15,489 | 500,586 |
| Menu layouts | 18,158 | 344,198 |
| Plugin and Steam helper | 16,402 | 676,161 |
| Texts | 1,943 | 134,703 |
| **Total** | **70,258** | **2,477,544** |

Counted in PartyUp 1.8.0 and the Manager 0.4.0, with blank lines and comments. Without blank lines it's 64,876. The menu layouts are made by a program, [`tools/pages.py`](tools/pages.py). Two scripts aren't counted, because they take the place of files from Northstar and the game. Documentation, fonts and lock files aren't either.

**Package:**
1. Put `steam_api64.dll` from the Steamworks SDK (`redistributable_bin/win64`) in `package/bin/`.
2. Run `python tools/build.py <folder> partyup`. It builds the plugin and the helper, puts them in `package/`, and makes the zip.

Use [`tools/build.py`](tools/build.py) for anything you share. A plain `cargo build` works too, but it leaves your user name inside the programs, as part of file paths.

**Manager:** `python tools/build.py <folder> manager` makes `PartyUp-Manager-<version>.exe`. It downloads releases from GitHub; only its fonts, icons and the small join script ([`installer/join-mod/`](installer/join-mod/)) are built in. `cargo test` runs its tests, and with `PARTYUP_DEV=<folder>` it runs with a made-up PC in that folder instead of the real one (see `installer/src/sys/dev.rs`). For Linux, `tools/linux/build.sh` makes the AppImage. With `PARTYUP_STORE=Flathub` it builds the version for that app store, which never updates itself, and `OFFLINE=1` builds from vendored sources.

For scripts, the installer also takes `PartyUp-Manager.exe /install | /update | /uninstall [/path "<Titanfall 2 folder>"] [/beta] [/quiet]`. `/update` installs the newest GitHub release (`/beta` or `/alpha` includes pre-releases). `/quiet` shows no windows, and the exit code is 0 on success.

**Release:**
1. Raise the version in `package/manifest.json`, `mod.json`, and both `Cargo.toml` files.
2. Add a `CHANGELOG.md` entry.
3. Upload the zip to Thunderstore under team `zerofoxtrotalpha`.
4. Attach the zip to a GitHub release targeting the matching branch (see [docs/branches.md](docs/branches.md)). Manager releases are separate: tag `manager-<version>` and attach `PartyUp-Manager-<version>.exe` and the AppImage.

## Credits and license

PartyUp and the PartyUp Manager are designed, built and maintained by **David Vernon** ([ZeroFoxtrotAlpha](https://github.com/ZeroFoxtrotAlpha)). Development is AI-assisted, given the size of the project.

MIT License, © 2026 David Vernon. See [LICENSE](LICENSE). Voice chat uses the [Opus](https://opus-codec.org) codec; its license is in [`package/THIRD-PARTY.txt`](package/THIRD-PARTY.txt). The licenses of the Manager's fonts and icons are in [`installer/THIRD-PARTY.txt`](installer/THIRD-PARTY.txt).

`package/mods/ZeroFoxtrotAlpha.PartyUp/mod/scripts/vscripts/ui/menu_lobby.nut` is a modified copy of Northstar.Client's lobby menu (MIT, R2Northstar), and `sh_postgame_data.gnut` takes the place of the game's script of the same name. Built with [rrplug](https://crates.io/crates/rrplug) and Valve's Steamworks SDK. Not affiliated with Respawn, EA, Valve or the Northstar team.
