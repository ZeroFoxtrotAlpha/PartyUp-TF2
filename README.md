<p align="center"><img src="docs/images/icon.png" width="160" alt="PartyUp icon"></p>

# PartyUp

**Steam parties for Titanfall 2 Northstar.** Invite your Steam friends from inside the game, and stay together from match to match: the party follows its leader, chats, talks, and plays private matches together.

Client-side only: servers don't need it. The party leader can also host a private match over native Steam P2P, with no port forwarding.

**[⬇ Download the PartyUp Manager](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/manager-0.3.0)** · [Website](https://zerofoxtrotalpha.github.io/PartyUp-TF2/) · [Wiki](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/wiki) · [Changelog](package/CHANGELOG.md) · [Report a bug](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/issues)

> **You're on `alpha`, for newer features that are lightly tested.** Right now it's the same as [1.7.0](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/1.7.0) on [`main`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/main).

## What's coming

- **PartyUp 1.8.0 and Manager 0.4.0 are planned for January 10, 2027,** with split screen, Frontier Defense, and Linux and the Steam Deck. [What's in them](#in-testing-180-and-manager-040)
- **New versions will be closed source,** starting with the next test build. PartyUp is free, and everything that's out now stays open source. [License and source](#license-and-source)
- **New versions won't be on Thunderstore.** You get them with the PartyUp Manager or from GitHub. 1.7.0 stays there for now.

## Screenshots

**The lobby:** Party in the main menu, and your party's chat at the bottom.

![The lobby with the Party menu and party chat](docs/images/1.7/lobby.jpg)

**The Party page:** everyone as a callsign card, and everything a party can do.

![Party page](docs/images/1.7/party-page.jpg)

**Voice Chat:** microphone, output, gain, volume and a live level.

![Voice Chat page](docs/images/1.7/voice-chat.jpg)

More pictures are in the wiki, under [What's New](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/wiki/What's-New).

## Features

- **Follow the leader.** When the party leader joins a server, everyone in the party joins it too, or waits for a slot when it's full.
- **Find a server** with room for the whole party.
- **Private matches** on the leader's PC, with no port forwarding and everyone's own loadouts.
- **Sync and Join.** Gets the mods a server needs and joins without a restart, so you stay in the party.
- **Party chat and voice chat,** in the lobby, in matches and across servers.
- **In a match:** a party list, markers and pings for party members on your team, and highlighted names on the scoreboard.
- **Steam and Discord.** Invite with Steam's friend picker or from the Party page. Friends can ask to join from Discord.
- **Borderless and Audio Output** in the game's own Video and Audio settings.
- Up to **8 players** per party.

## Install

### With the PartyUp Manager (easiest)

1. Download `PartyUp-Manager-0.3.0.exe` from [Manager 0.3.0](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/manager-0.3.0) and run it. If Windows says *"Windows protected your PC"*, click **More info → Run anyway**. The program isn't code-signed.
2. Click **Install Everything**. It gets Northstar and PartyUp, and keeps a backup of the version you had.
3. Click **Play**. In the game's menu, open **Party** and invite your friends.

The manager also shows what's being played on Northstar, joins servers with your party, and gets mods. It never installs Steam, the EA app or the game. More about it is in the [wiki](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/wiki/PartyUp-Manager).

![Servers in the PartyUp Manager](docs/images/manager/servers.jpg)

### By hand

Download the zip from [Releases](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/latest) and extract it into this folder. The name must match exactly, and `manifest.json` must sit directly inside it. Delete any older `zerofoxtrotalpha-PartyUp-*` folder.

```
Titanfall2\R2Northstar\packages\zerofoxtrotalpha-PartyUp-<version>\
```

### With other mod managers

- **r2modman and the Thunderstore Mod Manager** leave out PartyUp's plugin: you see its menus, but parties don't work. Remove PartyUp there, then pick your profile in the PartyUp Manager under **Playing With** and install it on **Home**. Your other mods can stay.
- **FlightCore** doesn't install mods with a plugin. You can still start the game from it.

### Uninstall

In the manager, use **Tools → Uninstall PartyUp**, or delete the `zerofoxtrotalpha-PartyUp-*` folder from `R2Northstar\packages\`.

## What you need

- Titanfall 2 **owned on Steam**, with Steam and the EA app installed and signed in.
- Northstar. The PartyUp Manager installs it for you.
- Windows 10 or 11, 64-bit. Linux, the Steam Deck and the Steam Machine are in testing. No ARM yet.
- PartyUp for everyone in the party. Servers don't need it.

### What your PC needs

PartyUp itself needs almost nothing extra. Only split screen, which comes with 1.8.0, takes more, because every player gets their own picture:

| Playing | Processor | Memory | Graphics memory |
|---|---|---|---|
| Alone on your screen | What Titanfall 2 needs | What Titanfall 2 needs | What Titanfall 2 needs |
| Split screen for 2 | 4 cores | 12 GB, better 16 GB | 4 GB |
| Split screen for 3 | 5 cores | 16 GB | 6 GB |
| Split screen for 4 | 6 cores | 16 GB | 8 GB |

- **Controllers for split screen:** one for each player.
- **Built-in graphics,** like in many laptops, use the PC's memory: then it takes 16 GB for two, and 24 GB for three or four.
- PartyUp checks your PC by itself and says how many can play. Frame rates on other PCs haven't been tested yet.

What Titanfall 2 needs is on [EA's page](https://www.ea.com/games/titanfall/titanfall-2/pc-system-requirements).

## Using it

Open **Party** in the lobby menu. Click a free place to invite someone, or a member for more options. The leader picks the match, and everyone follows.

| You want to | In the wiki |
|---|---|
| Know what every button does | [Party Page](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/wiki/Party-Page) |
| Invite friends, follow the leader, join servers with mods | [Inviting and Following](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/wiki/Inviting-and-Following) |
| Play a private match together | [Private Matches](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/wiki/Private-Matches) |
| Use `/p` commands or set keys | [Chat Commands](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/wiki/Chat-Commands) |

## In testing: 1.8.0 and Manager 0.4.0

- **Split screen** for up to four players on one PC, in private matches and Frontier Defense. A couch and friends online can play together.
- **Frontier Defense** in private matches: five waves, a shop, four maps and every difficulty. Only the host needs it.
- **Linux and SteamOS,** with a PartyUp Manager for them, and friends on Windows in the same party.
- **Controllers and touch:** every page works with a controller, and a Large Layout fits a Steam Deck or a TV.
- **Easy install and uninstall:** the manager installs itself, always shows the one next step, and takes everything out again if you like.
- **Fixed:** your loadouts stay yours on every map, you can see the password box, and only your party gets into a private match.

**You can try it now,** with [PartyUp 1.8.0-labs.1](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/1.8.0-labs.1) and [Manager 0.4.0-testing.1](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/manager-0.4.0-testing.1). It's an early test build: a first try on a real Steam Deck found problems with parties, touch and the manager's window, and split screen doesn't start when you open the game with Play. They're fixed for the next one. How to get it, how to go back and what else is known is under [In Testing](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/wiki/In-Testing), and what works on which device is on the [website](https://zerofoxtrotalpha.github.io/PartyUp-TF2/#where).

**Testers wanted:** friends in different homes, four people with four controllers, and anyone with a Linux PC, a Steam Deck, a Steam Machine or another handheld. [Tell us how it went](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/issues), also if everything worked.

## If something doesn't work

These are known in 1.7.0, and fixed in 1.8.0:

| Problem | What to do until then |
|---|---|
| Friends' loadouts go back to the default ones when a private match starts | Nothing helps for sure |
| **Connect with Password** shows no box to type in | Type the password anyway and press Enter, or join from the manager's **Servers** page |
| Somebody on your network can get into your private match without being in the party | Host only on a network you trust |
| The game crashes when it starts, after you picked **Borderless** | Delete `display.txt` in `%LOCALAPPDATA%\PartyUp`. That turns Borderless off |

Everything else is under [Troubleshooting](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/wiki/Troubleshooting). Found something new? [Open an issue](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/issues). In the manager, **Labs & Bug Reports** makes a file with everything that helps.

## What's next

- **1.8.0 and Manager 0.4.0, planned for January 10, 2027:** split screen, Frontier Defense, controllers, Linux and SteamOS, easy install and uninstall.
- **1.9.0:** campaign co-op with your party, AI enemies in private matches, the manager in the Steam store, and Remote Play Together if Steam allows it.
- **2.0.0:** VR support, VR multiplayer and VR co-op, and devices with an ARM processor. VR waits for the next version of [CircuitLord](https://github.com/CircuitLord/CircuitLordVRModInstaller)'s Titanfall 2 VR.

1.9.0 and 2.0.0 have no date. Everything else, and what changed in the plan, is in the **[roadmap](ROADMAP.md)**. Ideas are welcome: [open an issue](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/issues).

How PartyUp compares to Ion, FlightCore, VTOL, Viper, r2modman and Papa is on the [website](https://zerofoxtrotalpha.github.io/PartyUp-TF2/#compare).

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

How the open versions are built, and how their parts work together, is under [Building from Source](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/wiki/Building-from-Source).

## Credits

PartyUp and the PartyUp Manager are designed, built and maintained by **David Vernon** ([ZeroFoxtrotAlpha](https://github.com/ZeroFoxtrotAlpha)). Development is AI-assisted, given the size of the project.

Built with [rrplug](https://crates.io/crates/rrplug), Valve's Steamworks SDK and the [Opus](https://opus-codec.org) codec. The lobby menu is a modified copy of Northstar.Client's (MIT, R2Northstar), and `sh_postgame_data.gnut` takes the place of the game's script of the same name. The manager uses the fonts [Barlow](https://github.com/jpt/barlow) and [Chakra Petch](https://github.com/cadsondemak/Chakra-Petch) (SIL Open Font License) and icons from [Lucide](https://lucide.dev) (ISC). Their licenses are in [`package/THIRD-PARTY.txt`](package/THIRD-PARTY.txt) and [`installer/assets/`](installer/assets/).

© 2026 David Vernon. Not affiliated with Respawn, EA, Valve or the Northstar team.
