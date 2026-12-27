<p align="center"><img src="docs/images/icon.png" width="160" alt="PartyUp icon"></p>

# PartyUp Manager

**Gets Titanfall 2 ready for Northstar and PartyUp, and starts it.** One Windows app that installs and updates Northstar, PartyUp and your mods, shows who's playing where, and joins servers with your party.

**[⬇ Download Manager 0.3.0](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/manager-0.3.0)** · [Website](https://zerofoxtrotalpha.github.io/PartyUp-TF2/) · [Changelog](installer/CHANGELOG.md) · [Wiki](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/wiki) · [Report a bug](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/issues)

> **You're on `manager-stable`, which has the PartyUp Manager's stable releases.** New builds are tested on [`manager-testing`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/manager-testing). For PartyUp itself, see [`main`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/main).

## What's coming

- **Manager 0.4.0 and PartyUp 1.8.0 are planned for January 10, 2027.**
- **New versions will be closed source,** starting with the next test build. The manager is free, and everything that's out now stays open source. [License and source](#license-and-source)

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
2. If Windows says *"Windows protected your PC"*, click **More info → Run anyway**. The program isn't code-signed.
3. If you have an older manager, **Update** on Home gets this version.
4. To try testing builds, pick **Tools → Manager Updates → Testing**. The same switch takes you back to Stable.

**In testing: [Manager 0.4.0-testing.1](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/manager-0.4.0-testing.1).** It installs itself, always shows the one next step, checks and repairs everything with one button, and has an Uninstall page. It also runs on Linux, the Steam Deck and the Steam Machine, starts the game through Steam, and has mod profiles, mods from GitHub and GitLab, launch options and the official game. A first try on a real Steam Deck found problems with its window. They're fixed for the next test build.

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

The mod and the PartyUp Manager come out separately. New things are tested first, and reach stable when they've earned it.

| Branch | What it is | Current release |
|---|---|---|
| [`main`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/main) | **Stable.** For everyone | [1.7.0](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/1.7.0) |
| [`beta`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/beta) | **Beta.** Should work, may have bugs | The same as stable |
| [`alpha`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/alpha) | **Alpha.** Newer features, lightly tested | The same as stable |
| [`labs`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/labs) | **Labs.** Experiments and playtests. May not work at all | [1.8.0-labs.1](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/1.8.0-labs.1) |
| [`manager-stable`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/manager-stable) | **Manager, stable** | [Manager 0.3.0](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/manager-0.3.0) |
| [`manager-testing`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/manager-testing) | **Manager, testing** | [Manager 0.4.0-testing.1](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/manager-0.4.0-testing.1) |

In the PartyUp Manager, you pick the mod's channel under **Versions → PartyUp Channel**, and the manager's own under **Tools → Manager Updates**. Tags and file names are in [docs/branches.md](docs/branches.md).

## License and source

PartyUp is free. It has no ads, no accounts and nothing to buy.

- **What's out now is open source.** Everything up to PartyUp 1.8.0-labs.1 and Manager 0.4.0-testing.1 is under the [MIT License](LICENSE), and that doesn't change. The code is in this repository.
- **New versions will be closed source,** starting with the next test build. They get the [PolyForm Strict License](https://polyformproject.org/licenses/strict/1.0.0/): you may use PartyUp for anything that isn't commercial, but not reuse its code, change it, share your own version or sell it. Streams and videos are fine, also when they earn money.

You don't have to take our word for what it does: [What PartyUp Does on Your PC](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/wiki/What-PartyUp-Does-on-Your-PC) has everything it installs, saves and connects to, and how to remove it. More about the change is under [License and Source](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/wiki/License-and-Source).

How the open versions are built is under [Building from Source](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/wiki/Building-from-Source).

## Credits

PartyUp and the PartyUp Manager are designed, built and maintained by **David Vernon** ([ZeroFoxtrotAlpha](https://github.com/ZeroFoxtrotAlpha)). Development is AI-assisted, given the size of the project.

Built with [rrplug](https://crates.io/crates/rrplug), Valve's Steamworks SDK and the [Opus](https://opus-codec.org) codec. The lobby menu is a modified copy of Northstar.Client's (MIT, R2Northstar), and `sh_postgame_data.gnut` takes the place of the game's script of the same name. The manager uses the fonts [Barlow](https://github.com/jpt/barlow) and [Chakra Petch](https://github.com/cadsondemak/Chakra-Petch) (SIL Open Font License) and icons from [Lucide](https://lucide.dev) (ISC). Their licenses are in [`package/THIRD-PARTY.txt`](package/THIRD-PARTY.txt) and [`installer/assets/`](installer/assets/).

© 2026 David Vernon. Not affiliated with Respawn, EA, Valve or the Northstar team.
