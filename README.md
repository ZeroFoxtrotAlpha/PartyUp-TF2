<p align="center"><img src="docs/images/icon.png" width="160" alt="PartyUp icon"></p>

# PartyUp

**Steam parties for Titanfall 2 Northstar.** Invite your Steam friends from inside the game, and stay together from match to match: the party follows its leader, chats, talks, and plays private matches together.

Client-side only: servers don't need it. The party leader can also host a private match over native Steam P2P, with no port forwarding.

**[⬇ This test build: 1.8.0-labs.1](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/1.8.0-labs.1)** · [The stable version](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/1.7.0) · [Website](https://zerofoxtrotalpha.github.io/PartyUp-TF2/) · [Thunderstore](https://thunderstore.io/c/northstar/p/zerofoxtrotalpha/PartyUp/) · [Wiki](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/wiki) · [Changelog](package/CHANGELOG.md) · [Report a bug](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/issues)

> **You're on `labs`, for experiments and playtests. Things here may not work at all.** Right now it has [PartyUp 1.8.0-labs.1](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/1.8.0-labs.1), which nobody has played with friends or on a Steam Deck yet. For the Manager that goes with it, see [`manager-testing`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/manager-testing). The newest stable version is [1.7.0](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/1.7.0) on [`main`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/main).

## Screenshots

**The lobby:** Party in the main menu, and your party's chat at the bottom.

![The lobby with the Party menu and party chat](docs/images/1.7/lobby.jpg)

**The Party page:** everyone as a callsign card, and everything a party can do.

![Party page](docs/images/1.7/party-page.jpg)

**Voice Chat:** microphone, output, gain, volume and a live level.

![Voice Chat page](docs/images/1.7/voice-chat.jpg)

More pictures are with each part of [Using it](#using-it).

## Features

- **Follow the leader.** When the party leader joins a server, everyone in the party joins it too, or waits for a slot when it's full.
- **Find a server** with room for the whole party.
- **Private matches** on the leader's PC, with no port forwarding and everyone's own loadouts.
- **Split screen** for up to four players in private matches, together with friends online.
- **Frontier Defense** in private matches, written for PartyUp. Only the host needs it.
- **Sync and Join.** Gets the mods a server needs and joins without a restart, so you stay in the party.
- **Party chat and voice chat,** in the lobby, in matches and across servers.
- **In a match:** a party list, markers and pings for party members on your team, and highlighted names on the scoreboard.
- **Steam and Discord.** Invite with Steam's friend picker or from the Party page. Friends can ask to join from Discord.
- **Controller, touch and the couch:** every page works with a controller, and Large Layout makes them big enough for a Steam Deck's screen or a TV.
- **Borderless and Audio Output** in the game's own Video and Audio settings.
- **Windows and Linux,** with an app that sets everything up: the PartyUp Manager.
- Up to **8 players** per party.

## New in 1.8.0 and Manager 0.4.0

- **Split screen:** up to four of you on one screen, everybody with their own loadouts and settings. Friends can still join online.
- **Frontier Defense:** five waves, a Harvester to protect and a shop in between, on four maps and every difficulty. It comes with PartyUp, and only the PC that hosts needs it.
- **Linux and the Steam Deck:** PartyUp works there, and so does the PartyUp Manager. **Large Layout** has bigger pages for touch or a TV.
- **Controllers:** every page works with one. **D-pad Right** in a match pings, or opens Quick Chat when you hold it. Steam's keyboard opens for text boxes, and push to talk, ping and mute have a key from the start.
- **Private matches:** your loadouts are there the moment you join and stay yours on every map, and only your party gets in.
- **The PartyUp Manager** installs itself, shows the one thing to do next, fixes problems with one button, and has an Uninstall page. It starts the game through Steam, starts the official game, and has mod profiles, mods from a file, GitHub or GitLab, other Northstar versions and launch options.

**What still needs real testers:** private matches, split screen and Frontier Defense with friends in other homes, four players with four real controllers, Linux and Windows in one party, and all of it on a Linux PC, a Steam Deck, a Steam Machine or another handheld. What works where is in [docs/platforms.md](docs/platforms.md). [Tell us how it went](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/issues).

Every change is in the changelogs of [PartyUp](package/CHANGELOG.md) and [the Manager](installer/CHANGELOG.md).

## What you need

- Titanfall 2 **owned on Steam**, with Steam and the EA app installed and signed in.
- Northstar installed (the PartyUp Manager can install it). Start the game with the manager's **Play**, FlightCore, or a mod manager.
- On Linux, a Proton that Northstar runs in. The PartyUp Manager gets GE-Proton for that.
- Everyone in the party has PartyUp installed.

### What your PC needs

| Playing | Processor | Memory | Graphics memory |
|---|---|---|---|
| Alone on your screen | What Titanfall 2 needs | What Titanfall 2 needs | What Titanfall 2 needs |
| Split screen for 2 | 4 cores | 12 GB, better 16 GB | 4 GB |
| Split screen for 3 | 5 cores | 16 GB | 6 GB |
| Split screen for 4 | 6 cores | 16 GB | 8 GB |

PartyUp itself needs almost nothing extra. The numbers are for split screen, because every player gets their own picture. PartyUp checks your PC by itself and says how many can play. Closing other programs helps. What Titanfall 2 needs is on [EA's page](https://www.ea.com/games/titanfall/titanfall-2/pc-system-requirements).

- **Controllers for split screen:** one controller for each player, or mouse and keyboard for one of them.
- **Built-in graphics:** if the graphics are built into the processor, like in many laptops, they use the PC's memory: then it takes 16 GB for two, and 24 GB for three or four.
- **System:** Windows 10 or 11, 64-bit. Linux, the Steam Deck with 2 players and the Steam Machine with 4 are in testing. No ARM yet.
- **Frame rates** on other PCs haven't been tested yet. Split screen is only in the test version, 1.8.0.

## Release channels

PartyUp has two things that ship separately, each with its own branches and releases: **the mod**, and **the PartyUp Manager** (the app for Windows and Linux that installs and updates it).

| Branch | What it is | Current release |
|---|---|---|
| [`main`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/main) | **Stable.** For everyone; the only channel on Thunderstore | [1.7.0](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/1.7.0) |
| [`beta`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/beta) | **Beta.** Should work, but isn't stable yet and may have bugs | 1.7.0, the same as stable until the next test build |
| [`alpha`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/alpha) | **Alpha.** Less aggressive test branch: newer features, lightly tested | 1.7.0, the same as stable until the next test build |
| [`labs`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/labs) | **Labs.** Experiments and playtests. May not work at all | [1.8.0-labs.1](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/1.8.0-labs.1), in testing |
| [`manager-stable`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/manager-stable) | **Manager, stable.** Released PartyUp Manager versions | [Manager 0.3.0](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/manager-0.3.0) |
| [`manager-testing`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/manager-testing) | **Manager, testing.** Unstable or experimental manager builds | [Manager 0.4.0-testing.1](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/manager-0.4.0-testing.1), in testing |

Changes are tested on one of the test channels before they reach stable. Pick your mod channel in the PartyUp Manager under **Versions → PartyUp Channel**. Beta, Alpha and Labs show up there while they have a test build that's newer than stable. The manager updates itself from manager releases only; **Tools → Manager Updates** switches between Stable and Testing. Tags, file names and how work moves between branches: **[docs/branches.md](docs/branches.md)**.

## Install

> **FlightCore can't install PartyUp**, because it doesn't install mods that have a plugin. Install it one of these ways, and keep starting the game from FlightCore if you like.

### Option 1: the PartyUp Manager (easiest)

**On Windows:**

1. If you have the PartyUp Manager, set **Tools → Manager Updates** to **Testing** and update it on Home. If not, download `PartyUp-Manager-0.4.0-testing.1.exe` from [Manager 0.4.0-testing.1](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/manager-0.4.0-testing.1) and open it. It installs itself, so it's in your Start menu from then on, and needs no admin rights.
2. Set **Versions → PartyUp Channel** to **Labs**. Home shows the next step until you're in the game, and gets Northstar and PartyUp on the way.
3. If Windows says *"Windows protected your PC"*, click **More info → Run anyway**. The program isn't code-signed; its source is in [`installer/`](installer/).

**On Linux and the Steam Deck,** one command installs the manager, puts it in your app menu and your Steam library, and sets up the game with GE-Proton, Northstar and PartyUp. On a Steam Deck, run it in Desktop Mode:

```
curl -fsSL https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/download/manager-0.4.0-testing.1/install-testing.sh | sh
```

It needs no password and only changes things in your home folder. After that you play from Game Mode: Titanfall 2's own Play button starts Northstar with PartyUp, and the manager in your library updates everything. Run the command again to update or repair, or with `| sh -s -- --uninstall` to remove it. The AppImage from the release works on its own, too.

**To go back to the stable versions,** set both to **Stable** again.

**Play** is always at the bottom left. It starts Steam and the EA app if they're closed, then the game through Steam. The arrow next to it picks Northstar or the official game. The manager never installs Steam, the EA app or the game.

- **Home**: what's installed, and updating it in one click. While you play, it shows where you are and who's in your party.
- **Servers**: what's being played on Northstar right now. **Join** gets the mods you're missing, and your party follows.
- **Mods**: your mods, profiles of which ones are on, and Thunderstore's to browse and install. **Add** takes a zip, or a GitHub or GitLab link. It also works with r2modman and Thunderstore Mod Manager profiles
- **Versions**: your **PartyUp Channel**, every PartyUp and Northstar release, and what's new in them
- **Network**: can this PC host and join private matches
- **Tools**: **Fix Problems**, folders, launch options, controller layouts, Large Layout, going back to the previous version, **Manager Updates** (Stable or Testing), uninstall
- **Labs & Bug Reports**: make a bug report zip (logs, mod list, versions, network check) and leave Labs

![Servers in the PartyUp Manager](docs/images/manager/servers.jpg)

More about it is on the [`manager-testing`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/manager-testing) branch.

Installs keep a backup of the PartyUp version you had and put it back if anything fails. It finds Titanfall 2 in Steam, the EA app or Origin, and updates itself.

### Option 2: By hand

Download `PartyUp-1.8.0-labs.1.zip` from [PartyUp 1.8.0-labs.1](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/1.8.0-labs.1). Extract it into this folder, with `1.8.0` as the version:

```
Titanfall2\R2Northstar\packages\zerofoxtrotalpha-PartyUp-<version>\
```

The folder name must match exactly, and `manifest.json` must sit directly inside it. If there's an older one next to it, PartyUp puts that away the next time you start the game.

### Option 3: r2modman or the Thunderstore Mod Manager

PartyUp 1.8.0 isn't on Thunderstore yet. To test this way, download `thunderstore-PartyUp-1.8.0-labs.1.zip` from [PartyUp 1.8.0-labs.1](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/1.8.0-labs.1), and pick it in the mod manager's settings under **Import local mod**.

These two only install a mod's scripts, and leave out PartyUp's plugin. Everything for it is in the package, so one step is left:

1. Install PartyUp like that. Then, in the mod manager's settings, browse to the profile folder.
2. Open `R2Northstar`, `mods`, `ZeroFoxtrotAlpha.PartyUp`, and start **Finish Installing**. On Linux, open a terminal there and type `sh finish-installing.sh`.
3. Start the game.

After that, your mod manager updates and removes PartyUp like any other mod. Close the game before you do.

### Uninstall

Open **Tools → Uninstall** in the PartyUp Manager, or remove **PartyUp Manager** in Windows' Installed Apps: both lead to the same page. It has two choices, and shows what goes and what stays:

- **Remove PartyUp** keeps Northstar and your other mods.
- **Put Titanfall 2 Back to Normal** also removes Northstar and its mods, and what was set up in Steam for them.

**Keep my settings for next time** is on. Your campaign saves and the game's own settings are never touched. Without the Manager, remove it in your mod manager, or delete the `zerofoxtrotalpha-PartyUp-*` folder from `R2Northstar\packages\`.

## Using it

**The Party page.** Open it from **Party** in the lobby menu, from **Party** at the bottom of the main menu, the pause menu and the private match lobby, or with a key. Your party shows as callsign cards. Click a free place to invite someone, or a member for more options.

**Inviting.** **Invite Friends** in the lobby menu opens Steam's own friend picker right over the game. **Invite Friends** on the Party page has the full list: whoever is in Titanfall 2 first, search, and people you've played with. Click someone to invite them; a party starts by itself. They can accept from Steam, or from the invite that comes up in the lobby.

**Following.** The leader picks the match and everyone follows. In the middle of a match you get a countdown first. If the server is full, you wait and join when a slot opens. If you leave on purpose or get kicked, you aren't pulled back: use **Rejoin**. After a restart, PartyUp never joins anything on its own.

**Finding a server.** **Find a Server** joins the busiest one with room for the whole party. **Browse Servers** lists them all.

![The server list](docs/images/1.7/servers.jpg)

**Servers with mods.** If the leader's server needs mods you don't have, **Sync and Join** gets them from Thunderstore, turns them on and joins, without a restart. The Party page shows who's missing some.

**Ready up.** The leader can start once everyone is ready. Members who are AFK don't hold up the party.

**Private matches.** **Host Private Match** runs on the leader's PC, for party members only, with no port forwarding. Everyone brings their own loadouts.

![Private match lobby with party chat](docs/images/1.7/private-lobby.jpg)

**Split screen.** In your private match lobby, press **Start** on another controller, and that player is in the team list. Up to four of you share one screen, player one with a controller or with mouse and keyboard. Everybody uses the same menu; pick a player in the team list for their loadouts, controller settings and team. The screen splits when the match begins, and it's one again for the results. Friends from your party can play along online. **Split Screen** in Party Settings has the layout and everybody's name.

Each player besides you needs about 3 GB of free memory, and PartyUp says how many your PC can take: see [What your PC needs](#what-your-pc-needs). They play with your copy of the game and don't sign in, so it only works in private matches. Your account, loadouts and progress stay yours.

**Frontier Defense.** Pick it like any other mode in the private match lobby. Up to four of you protect the Harvester through five waves, and between waves there's a shop. If the Harvester falls, you play that wave again, twice at most (not on Insane). It works on Forwardbase Kodai, Black Water Canal, Homestead and Angel City. It runs on the PC that hosts, so nobody else needs anything for it. It's a mod of its own, **PartyUp Frontier Defense**, and you can turn it off without losing PartyUp.

**Chat and voice.** The chat box in the lobby is party chat. In a match, use `/p your message` or the Party Chat key. For voice chat, hold **B**, or pick **Always On**. **Voice Chat** on the Party page has your microphone and output, gain, volume, activation threshold and a microphone test.

![Quick chat](docs/images/1.7/quick-chat.jpg)

**Discord.** While you're in a party, Discord shows it as PartyUp Northstar, with your match, the score and your party's size. Friends who have the game open with PartyUp can ask to join from there, unless the party is private, and you let them in on the Party page. **Discord Status** in Party Settings has three choices: **Off**, **Next to Northstar's**, and **PartyUp Only**, which turns off Northstar's own Discord status. Before you remove PartyUp by hand, pick one of the others to get Northstar's back. The PartyUp Manager does that for you.

**Display and sound.** The game's Video page has **Borderless** in Display Mode, and its Audio page has **Audio Output**, to choose where you hear the game.

![Borderless in the game's Video settings](docs/images/1.7/video.jpg)

**In a match.** A small list shows your party. Teammates from your party have a marker, and you can ping things for each other. All of it can be turned off in **Party Settings**.

![Party page during a match](docs/images/1.7/party-page-match.jpg)

**Controllers and touch.** Every page works with a controller. In a match, tap **D-pad Right** to ping where you're looking, or hold it for Quick Chat. **Large Layout** in Party Settings makes the pages big enough for a touch screen or a TV; on **Auto** it's on for a Steam Deck and in Steam's Game Mode.

**Party Settings.** Following, the in-match display, sounds, privacy, Discord and your party's name are on one page.

![Party Settings](docs/images/1.7/party-settings.jpg)

**Help and Tools.** Key bindings, chat commands, a network check, updates and the PartyUp Manager.

![Help and Tools](docs/images/1.7/help-and-tools.jpg)

![PartyUp on the Key Bindings page](docs/images/1.7/key-bindings.jpg)

### Chat commands

| Command | What it does |
|---|---|
| `/p <message>` | Party chat |
| `/p help` | List every command |
| `/p accept` / `/p leave` | Join the party you were invited to / leave the party |
| `/p stay` / `/p follow` | Turn following the leader off / on (`/p follow` also retries after a pause) |
| `/p sync` | Get the mods the leader's match needs, then join |
| `/p letin` | Let in whoever asked to join from Discord |
| `/p ready` / `/p unready` | Mark yourself ready / take it back. The leader can only open the server browser or start a private match once everyone is ready |
| `/p q <1-8>` | Quick chat: Ready!, Need help!, Titan ready., On my way., Regroup!, ... |
| `/p lead <name>` | Hand leadership to another member (leader only) |
| `/p kick <name>` | Remove someone from the party (leader only) |
| `/p name <name>` | Name your party (leader only) |
| `/p mute <name>` / `/p unmute <name>` | Hide someone's party chat (saved) |
| `/p block <name>` / `/p unblock <name>` | No invites or party chat from someone (saved) |
| `/p fav <name>` / `/p unfav <name>` | Mark favorites (saved) |
| `/p dnd on/off/favorites` | Do Not Disturb: ignore all party invites, or allow only favorites |
| `/p private on/off` | Make your party invite-only |
| `/p delay <0-30>` | Seconds of warning before following the leader out of a match |
| `/p sounds on/off` | Sounds for party chat and notices |
| `/p compact on/off` | Keep party notices out of chat |
| `/p streamer on/off` | Hide friends' names on screen, including in party notices |
| `/p colorblind on/off` | Colorblind-friendly party chat colors |
| `/p rejoin` | Rejoin your last party (PartyUp never rejoins by itself) |
| `/p inviterecent` | Invite everyone from your last party (also `/p invitelast`) |
| `/p back` | Rejoin the match: members go to the leader's server; the leader goes back to the last match (within 15 minutes) and the party follows |
| `/p keys` | Open the Key Bindings page |
| `/p find [map or mode]` / `/p servers` | Join the busiest server with room for the party / list them all |
| `/p switch` | Switch teams in a private match lobby |
| `/p voice` | Open Voice Chat. `/p voice off/push/always/mute` changes the mode |
| `/p jam <link>` | Share a Spotify Jam link (or copy the link and use **Share Spotify Jam** on the Party page) |
| `/p settings` | Open Party Settings |
| `/p manager` | Open the PartyUp Manager |
| `/p diag` | Diagnostics for bug reports (also shows hosting state) |
| `/p host` / `/p host stop` | Host a private match for the party / stop hosting |
| `/p netcheck` | Check that you can host |
| `/p update` | Check GitHub for a newer PartyUp |
| `/p invite` | Open Invite Friends |

Every `/p` command also works in the console as `party <command>`, for example `party ready`.

### Key bindings

The game's **Controls > Mouse/Keyboard Bindings** page has a **PartyUp** section: the Party page, quick chat, party chat, push to talk, mute, ping, ready up and rejoin. Push to talk (B), ping (H) and mute (M) have a key from the start, unless you already use those letters. Any other party command can be bound from the console, for example `bind F7 "party q 1"`.

## Troubleshooting

| Problem | Fix |
|---|---|
| FlightCore: *"Plugin detected and install denied"* | Expected: FlightCore blocks all plugin mods. Use the PartyUp Manager or install by hand (see [Install](#install)). |
| PartyUp's menus are there, but the Party page has only one button, and you installed it with r2modman or the Thunderstore Mod Manager | They leave out PartyUp's plugin. See [Install](#install), Option 3. |
| A match with a custom map or mode ends for everyone with a script error | Often the map or the mode, not PartyUp. Try the same mode on one of the game's own maps, then send your log. |
| Party screen says Steam isn't available | Start Steam and sign in before launching Titanfall 2, or use **Play** in the PartyUp Manager. You must own Titanfall 2 on Steam. |
| Your antivirus removes `PartyUpSteam.exe` | It's a new unsigned program, and some antivirus programs flag those. Allow it, or build it yourself from [`plugin/`](plugin/). |
| Members don't follow the leader | If PartyUp says you're missing mods, pick **Sync and Join** on the Party page. Otherwise type `/p follow`: it turns following on and retries after a pause. Following pauses when you leave the leader's server yourself, after 3 failed joins, and right after the leader changes. The server's name must be unique. |
| Shift+Tab doesn't open the Steam overlay | Steam only adds its overlay to games it starts itself. The manager's **Play** (0.4.0 or newer) does that for you. Without the manager: in Steam, open Titanfall 2 → Properties, set the launch option to `-northstar`, and press Play in Steam. Take it out again to play on the official servers. |
| Northstar's Discord status is gone | **PartyUp Only** under Discord Status in Party Settings turns it off. Pick another choice and restart the game. If PartyUp is removed already, rename `R2Northstar\plugins\DiscordRPC.dll.off` back to `DiscordRPC.dll`. |
| A script error mentions `partyup` | Open an [issue](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/issues) with your newest log from `R2Northstar\logs\`. |

## Limits

- Teams are chosen by the server, so a client-side mod can't put party members on the same team.
- Following uses the exact server when the leader's game can identify it, and falls back to the server name when two servers share a name, map and mode.
- If the leader's server needs mods a member doesn't have, they stay behind until they pick **Sync and Join**. PartyUp can only get mods that are on Thunderstore, and mods with a plugin need a game restart.
- Up to 8 people per party.

## How it compares

These projects do different jobs, and you can use several of them together.

| Project | What it is | Good for |
|---|---|---|
| **PartyUp** | A mod that adds Steam parties to Northstar, and an app for Windows and Linux that sets it up. | Playing Northstar with Steam friends and staying together. |
| **[Ion](https://github.com/r2ion/Ion)** | A fork of Northstar. You use it instead of the regular one. | Playing on Northstar and the official servers from one client, with redesigned menus. |
| **[FlightCore](https://github.com/R2NorthstarTools/FlightCore)** | An installer, updater and mod manager for Northstar. | A quick setup on Windows or Linux, and testing pre-release versions of Northstar. |
| **[VTOL](https://github.com/R2NorthstarTools/VTOL)** | A Windows mod manager for Northstar with many extra tools. | Skins, running a dedicated server, and packaging your own mods. |
| **[Viper](https://github.com/0neGal/viper)** | A launcher, updater and mod manager for Northstar. | Starting Northstar or the official game from one place, on Windows or Linux. |
| **[r2modman](https://github.com/ebkr/r2modmanPlus)** | A mod manager for many games. Thunderstore Mod Manager is a version of it. | Modding more than one game, with separate profiles. |
| **[Papa](https://github.com/AnActualEmerald/papa)** | A command line tool that installs Northstar and mods. | People who prefer a terminal. |

**PartyUp and Ion.** Ion has friends' parties and private matches without port forwarding too, and brings your loadouts into them. It replaces Northstar, redesigns most menus and also plays on the official servers. PartyUp is a mod on top of Northstar: you invite Steam friends, the party follows the leader from server to server, and it has its own voice chat. The two haven't been tested together, and both change the lobby menu.

The full tables, feature by feature, are on the [website](https://zerofoxtrotalpha.github.io/PartyUp-TF2/#compare) and the [wiki](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/wiki/How-It-Compares).

## Roadmap

1.7.0 and Manager 0.3.0 are the stable versions. After that, in this order and without dates:

- **1.8.0 and Manager 0.4.0,** in testing now: split screen, Frontier Defense, controllers, Linux and SteamOS, easy install and uninstall.
- **1.9.0:** campaign co-op with your party, AI enemies in private matches, the manager in the Steam store, and Remote Play Together if Steam allows it.
- **2.0.0:** VR support, VR multiplayer and VR co-op, and devices with an ARM processor, like the Steam Frame. VR support is planned, but on hold: [CircuitLord](https://github.com/CircuitLord/CircuitLordVRModInstaller)'s next version of Titanfall 2 VR is coming soon and changes a lot, so PartyUp waits for it.

What changed in the plan, and why, is in **[ROADMAP.md](ROADMAP.md)**, with everything else. Ideas welcome: [open an issue](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/issues).

Every text of PartyUp and the Manager is in files of its own since 1.8.0, English only for the moment: [how to translate it](docs/translating.md).

## How it works

Connecting to Steam inside Titanfall 2's own process freezes the game's menus. So PartyUp keeps Steam in a separate helper program:

```
Squirrel scripts (menus, chat)  <->  PartyUp.dll (Northstar plugin)  <->  PartyUpSteam.exe  <->  Steam
```

- **`PartyUp.dll`** is loaded by Northstar. It starts the helper, talks to it over stdin/stdout, and exposes `PartyUp_*` functions to the game's scripts.
- **`PartyUpSteam.exe`** holds the Steam connection. A party is a friends-only Steam lobby; the lobby carries the leader's server and party chat. The helper also reads your friends list and sends invites. It exits when the game closes.
- **`steam_api64.dll`** is Valve's Steamworks runtime.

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
