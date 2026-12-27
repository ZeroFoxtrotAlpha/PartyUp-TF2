<p align="center"><img src="docs/images/icon.png" width="160" alt="PartyUp icon"></p>

# PartyUp Manager

**Gets Titanfall 2 ready for Northstar and PartyUp, and starts it.** One app for Windows and Linux that installs and updates Northstar, PartyUp and your mods, shows who's playing where, and joins servers with your party.

**[⬇ This test version: Manager 0.4.0-testing.1](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/manager-0.4.0-testing.1)** · [The stable version](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/manager-0.3.0) · [Website](https://zerofoxtrotalpha.github.io/PartyUp-TF2/) · [Changelog](installer/CHANGELOG.md) · [Wiki](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/wiki) · [Report a bug](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/issues)

> **You're on `manager-testing`, for unstable or experimental manager builds.** Right now it has [Manager 0.4.0-testing.1](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/manager-0.4.0-testing.1), an early test build. The newest stable version is [Manager 0.3.0](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/manager-0.3.0) on [`manager-stable`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/manager-stable). For PartyUp itself, see [`main`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/main) and, for testing, [`labs`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/labs).

## What's coming

- **Manager 0.4.0 and PartyUp 1.8.0 are planned for January 10, 2027.**
- **New versions will be closed source,** starting with the next test build. The manager is free, and everything that's out now stays open source. [License and source](#license-and-source)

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

## Known problems in this build

- **On a Steam Deck in Game Mode,** the window is too big for the screen: Play is cut off and covers other buttons. Turning off **Large Layout** under **Tools** may help.
- **In Desktop Mode, and on other Linux desktops with Wayland,** the window doesn't open. This starts it anyway, in a terminal: `env WAYLAND_DISPLAY= ~/.local/share/PartyUp/PartyUp-Manager-x86_64.AppImage`
- **Split screen** in PartyUp 1.8.0-labs.1 doesn't start when you open the game with Play.

All of them are fixed for the next test build, and still have to be tried on a real Steam Deck.

**What still needs real testers:** a Linux PC, a Steam Deck, a Steam Machine or a handheld with Windows, and PCs with other drives, accounts and mods than ours. What works where is in [docs/platforms.md](docs/platforms.md). [Tell us how it went](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/issues).

## Install

**On Windows:**

1. If you have a manager, set **Tools → Manager Updates** to **Testing** and click **Update** on Home. If not, download `PartyUp-Manager-0.4.0-testing.1.exe` from [Manager 0.4.0-testing.1](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/manager-0.4.0-testing.1) and run it.
2. If Windows says *"Windows protected your PC"*, click **More info → Run anyway**. The program isn't code-signed.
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

Built with [rrplug](https://crates.io/crates/rrplug), Valve's Steamworks SDK and the [Opus](https://opus-codec.org) codec. The lobby menu is a modified copy of Northstar.Client's (MIT, R2Northstar), and `sh_postgame_data.gnut` takes the place of the game's script of the same name. The manager uses the fonts [Barlow](https://github.com/jpt/barlow) and [Chakra Petch](https://github.com/cadsondemak/Chakra-Petch) (SIL Open Font License) and icons from [Lucide](https://lucide.dev) (ISC). Their licenses are in [`package/THIRD-PARTY.txt`](package/THIRD-PARTY.txt) and [`installer/THIRD-PARTY.txt`](installer/THIRD-PARTY.txt).

© 2026 David Vernon. Not affiliated with Respawn, EA, Valve or the Northstar team.
