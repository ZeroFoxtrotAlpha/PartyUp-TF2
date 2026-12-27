<p align="center"><img src="docs/images/icon.png" width="160" alt="PartyUp icon"></p>

# PartyUp

**Steam parties for Titanfall 2 Northstar.** Invite your Steam friends from inside the game, and stay together from match to match: the party follows its leader, chats, talks, and plays private matches together.

**[⬇ This test build: 1.8.0-labs.1](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/1.8.0-labs.1)** · [The stable version](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/1.7.0) · [Website](https://zerofoxtrotalpha.github.io/PartyUp-TF2/) · [Wiki](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/wiki) · [Changelog](package/CHANGELOG.md) · [Report a bug](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/issues)

> **You're on `labs`, for experiments and playtests. Things here may not work at all.** Right now it has [PartyUp 1.8.0-labs.1](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/1.8.0-labs.1). The manager that goes with it is on [`manager-testing`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/manager-testing). For everyday use, get [1.7.0](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/1.7.0) from [`main`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/main).

## What's coming

- **1.8.0 is planned for January 10, 2027.** Before that, there will be at least one more test build with the fixes below.
- **New versions will be closed source,** starting with that test build. PartyUp is free, and everything that's out now stays open source. [License and source](#license-and-source)
- **New versions won't be on Thunderstore.** You get them with the PartyUp Manager or from GitHub.

## New in 1.8.0 and Manager 0.4.0

- **Split screen:** up to four of you on one screen, everybody with their own loadouts and settings. Friends can still join online.
- **Frontier Defense:** five waves, a Harvester to protect and a shop in between, on four maps and every difficulty. It comes with PartyUp, and only the PC that hosts needs it.
- **Linux and the Steam Deck:** PartyUp and the PartyUp Manager run there. **Large Layout** has bigger pages for touch or a TV.
- **Controllers:** every page works with one. **D-pad Right** in a match pings, or opens Quick Chat when you hold it. Steam's keyboard opens for text boxes, and push to talk, ping and mute have a key from the start.
- **Private matches:** your loadouts are there the moment you join and stay yours on every map, and only your party gets in.
- **The PartyUp Manager** installs itself, shows the one thing to do next, fixes problems with one button, and has an Uninstall page. It starts the game through Steam, starts the official game, and has mod profiles, mods from a file, GitHub or GitLab, other Northstar versions and launch options.

Every change is in the changelogs of [PartyUp](package/CHANGELOG.md) and [the Manager](installer/CHANGELOG.md).

## Known problems in this build

- **Split screen doesn't start when you open the game with Play or from Steam.** You get an error with the number 87.
- **Clicking another player's name** in the split screen lobby can close the menu with a script error. Use a controller there.
- **On Linux and the Steam Deck, parties don't show up,** so nothing that needs one works there yet.
- **On the Steam Deck,** taps often do nothing, the manager is too big for the screen in Game Mode and doesn't open in Desktop Mode, and its button in the game can freeze it.
- **Split screen needs a controller for each player.** Mouse and keyboard next to a controller doesn't work reliably.
- In split screen, voice chat is only for the first player, and the first start takes longer for each of them.
- With four players in Frontier Defense, 16 GB is just enough, so close other programs first.
- Frontier Defense has no Sniper Titans, mortar Spectres or Titan levels. War Games, Thaw, Drydock and Rise are greyed out, because enemies get stuck there.

The first four are fixed for the next test build, and still have to be tried on a real Steam Deck.

## Try it

**On Windows:**

1. In the PartyUp Manager, set **Tools → Manager Updates** to **Testing** and update it on Home. If you don't have it, download `PartyUp-Manager-0.4.0-testing.1.exe` from [Manager 0.4.0-testing.1](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/manager-0.4.0-testing.1) and open it. It needs no admin rights. If Windows says *"Windows protected your PC"*, click **More info → Run anyway**. The program isn't code-signed.
2. Set **Versions → PartyUp Channel** to **Labs**. Home shows the next step until you're in the game.

**On Linux and the Steam Deck,** run this in a terminal. On a Steam Deck, switch to Desktop Mode first; there it's called Konsole:

```
curl -fsSL https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/download/manager-0.4.0-testing.1/install-testing.sh | sh
```

It needs no password and only changes things in your home folder.

**To go back,** set both to **Stable**. Your settings stay. On Linux there's no stable version yet: run the command again with `| sh -s -- --uninstall`.

**By hand:** extract `PartyUp-1.8.0-labs.1.zip` into this folder, with `1.8.0` as the version. `manifest.json` must sit directly inside it.

```
Titanfall2\R2Northstar\packages\zerofoxtrotalpha-PartyUp-<version>\
```

### Uninstall

Open **Tools → Uninstall** in the manager. **Remove PartyUp** keeps Northstar and your other mods. **Put Titanfall 2 Back to Normal** removes them, too. The page shows what goes and what stays. Your campaign saves and the game's own settings are never touched.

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

## Playing it

**Split screen.** In your private match lobby, press **Start** on another controller, and that player is in the team list. Pick a player there for their loadouts, controller settings and team. The screen splits when the match begins, and it's one again for the results. Friends from your party can play along online. The others play with your copy of the game and don't sign in, so it only works in private matches.

**Frontier Defense.** Pick it like any other mode in the private match lobby. Up to four of you protect the Harvester through five waves, with a shop in between. If the Harvester falls, you play that wave again, twice at most (not on Insane). It works on Forwardbase Kodai, Black Water Canal, Homestead and Angel City.

**Controllers and touch.** In a match, tap **D-pad Right** to ping where you're looking, or hold it for Quick Chat. **Large Layout** in Party Settings makes the pages big enough for a touch screen or a TV; on **Auto** it's on for a Steam Deck and in Steam's Game Mode.

Everything else works like in 1.7.0, and is in the [wiki](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/wiki).

## Testers wanted

- Private matches, split screen and Frontier Defense with friends in other homes
- Four players on one screen, with four real controllers
- A Linux PC, a Steam Deck, a Steam Machine or a handheld with Windows
- Windows and Linux in one party

What works where is in [docs/platforms.md](docs/platforms.md). [Tell us how it went](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/issues), also if everything worked. In the manager, **Labs & Bug Reports** makes a file with everything that helps to find a problem.

## What's next

- **1.8.0 and Manager 0.4.0, planned for January 10, 2027:** split screen, Frontier Defense, controllers, Linux and SteamOS, easy install and uninstall.
- **1.9.0:** campaign co-op with your party, AI enemies in private matches, the manager in the Steam store, and Remote Play Together if Steam allows it.
- **2.0.0:** VR support, VR multiplayer and VR co-op, and devices with an ARM processor. VR waits for the next version of [CircuitLord](https://github.com/CircuitLord/CircuitLordVRModInstaller)'s Titanfall 2 VR.

1.9.0 and 2.0.0 have no date. Everything else, and what changed in the plan, is in the **[roadmap](ROADMAP.md)**. Ideas are welcome: [open an issue](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/issues).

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

How the open versions are built is under [Building from Source](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/wiki/Building-from-Source). Every text of PartyUp and the manager is in files of its own since 1.8.0, English only for the moment.

## Credits

PartyUp and the PartyUp Manager are designed, built and maintained by **David Vernon** ([ZeroFoxtrotAlpha](https://github.com/ZeroFoxtrotAlpha)). Development is AI-assisted, given the size of the project.

Built with [rrplug](https://crates.io/crates/rrplug), Valve's Steamworks SDK and the [Opus](https://opus-codec.org) codec. The lobby menu is a modified copy of Northstar.Client's (MIT, R2Northstar), and `sh_postgame_data.gnut` takes the place of the game's script of the same name. The manager uses the fonts [Barlow](https://github.com/jpt/barlow) and [Chakra Petch](https://github.com/cadsondemak/Chakra-Petch) (SIL Open Font License) and icons from [Lucide](https://lucide.dev) (ISC). Their licenses are in [`package/THIRD-PARTY.txt`](package/THIRD-PARTY.txt) and [`installer/THIRD-PARTY.txt`](installer/THIRD-PARTY.txt).

© 2026 David Vernon. Not affiliated with Respawn, EA, Valve or the Northstar team.
