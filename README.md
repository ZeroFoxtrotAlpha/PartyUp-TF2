<p align="center"><img src="docs/images/icon.png" width="160" alt="PartyUp icon"></p>

# PartyUp

**Steam parties for Titanfall 2 Northstar.** Invite your Steam friends from inside the game, and stay together from match to match: the party follows its leader, chats, talks, and plays private matches together.

Client-side only: servers don't need it. The party leader can also host a private match over native Steam P2P, with no port forwarding.

**[⬇ Download the PartyUp Manager](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/manager-0.3.0)** · [Website](https://zerofoxtrotalpha.github.io/PartyUp-TF2/) · [Thunderstore](https://thunderstore.io/c/northstar/p/zerofoxtrotalpha/PartyUp/) · [Wiki](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/wiki) · [Changelog](package/CHANGELOG.md) · [Report a bug](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/issues)

> **You're on `alpha`, the less aggressive test branch.** It gets newer features with light testing. Right now it's the same as [1.7.0](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/1.7.0) on [`main`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/main).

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
- **Sync and Join.** Gets the mods a server needs and joins without a restart, so you stay in the party.
- **Party chat and voice chat,** in the lobby, in matches and across servers.
- **In a match:** a party list, markers and pings for party members on your team, and highlighted names on the scoreboard.
- **Steam and Discord.** Invite with Steam's friend picker or from the Party page. Friends can ask to join from Discord.
- **Borderless and Audio Output** in the game's own Video and Audio settings.
- Up to **8 players** per party.

## New in 1.7

Since 1.6.1, the last stable version:

- **New pages** for the party, settings, voice chat, servers and inviting friends.
- **Find a Server** with room for the whole party, and a wait for a slot when the leader's server is full.
- **Sync and Join** for servers that need mods.
- **Voice chat** in menus, matches and across servers.
- **In a match:** the party list, markers, pings, a quick chat wheel and scoreboard highlights.
- **Private matches:** party chat and invites in the lobby, only the leader starts, and loadout changes are kept.
- **Discord, Steam and Spotify:** your party in your status, Ask to Join, and sharing a Jam.
- **Borderless and Audio Output** in the game's settings.
- **Works with the PartyUp Manager:** pick a server there and the party goes.
- **Fixed:** following the leader to public servers and to servers with long names, loadouts reverting, the Scoreboard tab closing the menus, and Capture the Flag on maps without flags.

Every change is in the [changelog](package/CHANGELOG.md).

## In testing: 1.8.0 and Manager 0.4.0

Finished, but nobody has played it with friends or on a Steam Deck yet. The stable versions stay 1.7.0 and 0.3.0 until that's done.

- **Split screen** for up to four players on one PC, in private matches and Frontier Defense. A couch and friends online can play together.
- **Frontier Defense** in private matches: five waves, a shop, four maps and every difficulty. Only the host needs it.
- **Linux and SteamOS,** with a PartyUp Manager for them, and friends on Windows in the same party.
- **Controllers and touch:** every page works with a controller, and a Large Layout fits a Steam Deck or a TV.
- **Easy install and uninstall:** the manager installs itself, always shows the one next step, and takes everything out again if you like.
- **Fixed:** your loadouts stay yours on every map, you can see the password box, and only your party gets into a private match.

**Want to try it?** Get it from [PartyUp 1.8.0-labs.1](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/1.8.0-labs.1) and [Manager 0.4.0-testing.1](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/manager-0.4.0-testing.1); both say what isn't tested yet and how to go back. We're looking for testers with a Linux PC, a Steam Deck, a Steam Machine or another handheld, and for four players on one screen. [Tell us how it went](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/issues).

What works on which device is on the [website](https://zerofoxtrotalpha.github.io/PartyUp-TF2/#where).

## What you need

- Titanfall 2 **owned on Steam**, with Steam and the EA app installed and signed in.
- Northstar installed (the PartyUp Manager can install it). Start the game with the manager's **Play**, FlightCore, or a mod manager.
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

PartyUp has two things that ship separately, each with its own branches and releases: **the mod**, and **the PartyUp Manager** (the Windows app that installs and updates it).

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

> **FlightCore can't install PartyUp.** FlightCore refuses every mod that contains a plugin (a `.dll`), and PartyUp needs one to talk to Steam. Install it one of these ways. You can keep launching from FlightCore if you like.

### Option 1: the PartyUp Manager (easiest)

1. Download `PartyUp-Manager-0.3.0.exe` from [Manager 0.3.0](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/manager-0.3.0).
2. Run it. On first run it installs what's missing: Northstar and PartyUp (the newest build on your channel, Stable unless you change it). It offers to close Titanfall 2 first if it's open.
3. If Windows says *"Windows protected your PC"*, click **More info → Run anyway**. The program isn't code-signed; its source is in [`installer/`](installer/).

**Play** is always at the bottom left. It starts Steam and the EA app if they're closed, then the game with Northstar. The manager never installs Steam, the EA app or the game.

- **Home**: what's installed, and updating it in one click. While you play, it shows where you are and who's in your party.
- **Servers**: what's being played on Northstar right now. **Join** gets the mods you're missing, and your party follows.
- **Mods**: your mods, and Thunderstore's to browse and install, for the game folder or an r2modman / Thunderstore Mod Manager profile
- **Versions**: your **PartyUp Channel**, and every release with what's new in it
- **Network**: can this PC host and join private matches
- **Tools**: folders, Northstar on its own, **Install from a Zip File**, going back to the previous version, **Manager Updates** (Stable or Testing), uninstall
- **Labs & Bug Reports**: make a bug report zip (logs, mod list, versions, network check) and leave Labs

![Servers in the PartyUp Manager](docs/images/manager/servers.jpg)

More about it is on the [`manager-stable`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/manager-stable) branch.

Installs keep a backup of the PartyUp version you had and put it back if anything fails. It finds Titanfall 2 in Steam, the EA app or Origin, and updates itself.

### Option 2: with an r2modman or Thunderstore Mod Manager profile

**These two don't install all of PartyUp.** They copy a mod's scripts and leave out its plugin, so you see PartyUp's menus, but parties don't work. If you have PartyUp from one of them, remove it there first. Then pick your profile in the PartyUp Manager under **Playing With**, above **Play**, and install PartyUp on **Home**. You can keep your other mods in r2modman.

**In 1.8.0,** which is in testing, the package for Thunderstore has a small script for that. Once it's there, these two need one more step, and then they update PartyUp like any other mod.

By hand works, too: in r2modman, open **Settings → Browse profile folder**, and extract the zip from [Releases](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/latest) into `R2Northstar\packages\zerofoxtrotalpha-PartyUp-<version>\` there.

### Option 3: By hand

Download the zip from [Releases](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/latest). Extract it into:

```
Titanfall2\R2Northstar\packages\zerofoxtrotalpha-PartyUp-<version>\
```

The folder name must match exactly, and `manifest.json` must sit directly inside it. Delete any older `zerofoxtrotalpha-PartyUp-*` folder.

### Uninstall

Run `PartyUp-Manager.exe` and use **Tools → Uninstall PartyUp**, or delete the `zerofoxtrotalpha-PartyUp-*` folder from `R2Northstar\packages\`.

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

**Chat and voice.** The chat box in the lobby is party chat. In a match, use `/p your message` or the Party Chat key. For voice chat, set **Party Push to Talk** in the game's Key Bindings, or pick **Always On**. **Voice Chat** on the Party page has your microphone and output, gain, volume, activation threshold and a microphone test.

![Quick chat](docs/images/1.7/quick-chat.jpg)

**Discord.** While you're in a party, Discord shows it as PartyUp Northstar, with your match, the score and your party's size. Friends who have the game open with PartyUp can ask to join from there, unless the party is private, and you let them in on the Party page. **Discord Status** in Party Settings has three choices: **Off**, **Next to Northstar's**, and **PartyUp Only**, which turns off Northstar's own Discord status. Before you remove PartyUp by hand, pick one of the others to get Northstar's back. The PartyUp Manager does that for you.

**Display and sound.** The game's Video page has **Borderless** in Display Mode, and its Audio page has **Audio Output**, to choose where you hear the game.

![Borderless in the game's Video settings](docs/images/1.7/video.jpg)

**In a match.** A small list shows your party. Teammates from your party have a marker, and you can ping things for each other. All of it can be turned off in **Party Settings**.

![Party page during a match](docs/images/1.7/party-page-match.jpg)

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

The game's **Controls > Mouse/Keyboard Bindings** page has a **PartyUp** section: the Party page, quick chat, party chat, push to talk, mute, ping, ready up and rejoin. Any other party command can be bound from the console, for example `bind F7 "party q 1"`.

## Troubleshooting

| Problem | Fix |
|---|---|
| FlightCore: *"Plugin detected and install denied"* | Expected: FlightCore blocks all plugin mods. Use the PartyUp Manager or install by hand (see [Install](#install)). |
| PartyUp's menus are there, but it never connects, and you installed it with r2modman or the Thunderstore Mod Manager | They leave out PartyUp's plugin. See [Install](#install), Option 2. |
| Your loadouts go back to the default ones when a private match starts | A known problem in 1.7.0. Fixed in 1.8.0, which is in testing. |
| **Connect with Password** shows no box to type in | A known problem in 1.7.0: the box is hidden. Type the password and press Enter, or join from the manager's **Servers** page, which asks for it. Fixed in 1.8.0. |
| A match with a custom map or mode ends for everyone with a script error | Often the map or the mode, not PartyUp. Try the same mode on one of the game's own maps, then send your log. |
| Party screen says Steam isn't available | Start Steam and sign in before launching Titanfall 2, or use **Play** in the PartyUp Manager. You must own Titanfall 2 on Steam. |
| Your antivirus removes `PartyUpSteam.exe` | It's a new unsigned program, and some antivirus programs flag those. Allow it, or build it yourself from [`plugin/`](plugin/). |
| Members don't follow the leader | If PartyUp says you're missing mods, pick **Sync and Join** on the Party page. Otherwise type `/p follow`: it turns following on and retries after a pause. Following pauses when you leave the leader's server yourself, after 3 failed joins, and right after the leader changes. The server's name must be unique. |
| Shift+Tab doesn't open the Steam overlay | Steam only adds its overlay to games it starts itself. In Steam, open Titanfall 2 → Properties, set the launch option to `-northstar`, and press Play in Steam. Take it out again to play on the official servers. |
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
| **PartyUp** | A mod that adds Steam parties to Northstar, and an app that sets it up. | Playing Northstar with Steam friends and staying together. |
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

MIT License, © 2026 David Vernon. See [LICENSE](LICENSE). Voice chat uses the [Opus](https://opus-codec.org) codec; its license is in [`package/THIRD-PARTY.txt`](package/THIRD-PARTY.txt).

`package/mods/ZeroFoxtrotAlpha.PartyUp/mod/scripts/vscripts/ui/menu_lobby.nut` is a modified copy of Northstar.Client's lobby menu (MIT, R2Northstar), and `sh_postgame_data.gnut` takes the place of the game's script of the same name. Built with [rrplug](https://crates.io/crates/rrplug) and Valve's Steamworks SDK. Not affiliated with Respawn, EA, Valve or the Northstar team.
