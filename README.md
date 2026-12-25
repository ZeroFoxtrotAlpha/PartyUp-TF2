<p align="center"><img src="docs/images/icon.png" width="160" alt="PartyUp icon"></p>

# PartyUp

**Steam parties for Titanfall 2 Northstar.** Invite your Steam friends from inside the game, and stay together from match to match: the party follows its leader, chats, talks, and plays private matches together.

Client-side only: servers don't need it. The party leader can also host a private match over native Steam P2P, with no port forwarding.

**[⬇ Download the PartyUp Manager](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/manager-0.2.1)** · [Thunderstore](https://thunderstore.io/c/northstar/p/zerofoxtrotalpha/PartyUp/) · [Wiki](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/wiki) · [Changelog](package/CHANGELOG.md) · [Report a bug](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/issues)

> **You're on `labs`, for experiments and playtests. Things here may not work at all.** This is [1.7.0-labs.3](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/1.7.0-labs.3): everything on the [roadmap](ROADMAP.md) up to 2.0 in one build, not tested with a full party yet. For the stable version use [`main`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/main).

## Screenshots

**Invite Friends:** your Steam friends list in the game, with search (friends' names blurred here).

![Invite Friends screen](docs/images/invite-friends.png)

**Lobby party chat:** the bottom chat box shows your party and carries party messages.

![Lobby party chat](docs/images/party-chat.png)

**Party screen:** create a party, invite friends, follow or leave.

![Party screen](docs/images/party-screen.png)

## Features

- **Invite Friends screen.** Your Steam friends list in the game, with a search box. Titanfall 2 players are listed first.
- **Follow the leader.** When the party leader joins a server, everyone in the party joins it too, or waits for a slot when it's full.
- **Find a server** with room for the whole party.
- **Private matches** on the leader's PC, with no port forwarding and everyone's own loadouts.
- **Party chat and voice chat,** in the lobby, in matches and across servers.
- **In a match:** a party list, markers and pings for party members on your team, and highlighted names on the scoreboard.
- **Steam invites.** Friends accept from the Steam notification or your name in their friends list.
- Up to **8 players** per party.

## Requirements

- Titanfall 2 **owned on Steam**, with Steam and the EA app installed and signed in.
- Northstar installed (the PartyUp Manager can install it). Start the game with the manager's **Play**, FlightCore, or a mod manager.
- Everyone in the party has PartyUp installed.

## Release channels

PartyUp has two things that ship separately, each with its own branches and releases: **the mod**, and **the PartyUp Manager** (the Windows app that installs and updates it).

| Branch | What it is | Current release |
|---|---|---|
| [`main`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/main) | **Stable.** For everyone; the only channel on Thunderstore | [1.6.1](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/1.6.1) |
| [`beta`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/beta) | **Beta.** Should work, but isn't stable yet and may have bugs | [1.6.2-beta.1](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/1.6.2-beta.1): the relay follow fix |
| [`alpha`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/alpha) | **Alpha.** Less aggressive test branch: newer features, lightly tested | [1.6.2-alpha.1](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/1.6.2-alpha.1): keeps loadout changes from private matches |
| [`labs`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/labs) | **Labs.** Experiments and invited playtests. May not work at all | [1.7.0-labs.3](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/1.7.0-labs.3): new menus, server finder, party HUD, voice chat, Sync and Join, Discord status |
| [`manager-stable`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/manager-stable) | **Manager, stable.** Released PartyUp Manager versions | [Manager 0.2.1](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/manager-0.2.1) |
| [`manager-testing`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/manager-testing) | **Manager, testing.** Unstable or experimental manager builds | None right now: 0.2.1 is stable |

Since 1.6.1, every change goes to beta before stable. Pick your mod channel in the PartyUp Manager under **Versions → PartyUp Channel**. The manager updates itself from manager releases only; **Tools → Manager Updates** switches between Stable and Testing. Tags, file names and how work moves between branches: **[docs/branches.md](docs/branches.md)**.

## Install

> **FlightCore can't install PartyUp.** FlightCore refuses every mod that contains a plugin (a `.dll`), and PartyUp needs one to talk to Steam. Install it one of these ways. You can keep launching from FlightCore if you like.

### Option 1: the PartyUp Manager (easiest)

1. Download `PartyUp-Manager-0.2.1.exe` from [Manager 0.2.1](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/manager-0.2.1).
2. Run it. On first run it installs what's missing: Northstar and PartyUp (the newest build on your channel, Stable unless you change it). It offers to close Titanfall 2 first if it's open.
3. If Windows says *"Windows protected your PC"*, click **More info → Run anyway**. The program isn't code-signed; its source is on the [`manager-stable`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/manager-stable/installer) and [`manager-testing`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/manager-testing/installer) branches.

The manager is one window with tabs:
- **Home**: a checklist of what PartyUp needs (**Steam**, **EA App**, **Titanfall 2**, **Northstar**, **PartyUp**, **PartyUp Manager**), each OK, Missing or Update.
  - **Install Everything / Update Everything** installs or updates Northstar and PartyUp in one click, and updates the manager last.
  - **Play** starts Steam and the EA app if they're closed, then the game with Northstar.
  - It doesn't install Steam, the EA app or the game; **Install in Steam** opens Titanfall 2's Steam page.
- **Versions**: your **PartyUp Channel** (Stable, Beta, Alpha, Labs), the newest build on each, and **All Versions** to install any release, older ones included
- **Mods**: the mods in your Titanfall 2 folder and in each r2modman or Thunderstore Mod Manager profile, with version and on/off
- **Network**: **Check My Network**: can this PC host and join private matches
- **Tools**: **Folders** (Titanfall 2, and `steam.exe` / `EADesktop.exe` if the manager can't find them), Northstar on its own, PartyUp and log folders, **Install from a Zip File**, restore the previous version, **Manager Updates** (Stable or Testing), uninstall
- **Labs & Bug Reports**: make a bug report zip (logs, mod list, versions, network check) and leave Labs

Installs keep a backup of the PartyUp version you had and put it back if anything fails. It finds Titanfall 2 in Steam, the EA app or Origin, and updates itself.

### Option 2: r2modman or Thunderstore Mod Manager

Pick **Northstar**, search for **PartyUp**, and install. Both managers install plugins. Thunderstore only has stable releases, and each update waits for a moderator's approval.

### Option 3: By hand

Download the zip from [Thunderstore](https://thunderstore.io/c/northstar/p/zerofoxtrotalpha/PartyUp/) or [Releases](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/latest). Extract it into:

```
Titanfall2\R2Northstar\packages\zerofoxtrotalpha-PartyUp-<version>\
```

The folder name must match exactly, and `manifest.json` must sit directly inside it. Delete any older `zerofoxtrotalpha-PartyUp-*` folder.

### Uninstall

Run `PartyUp-Manager.exe` and use **Tools → Uninstall PartyUp**, or delete the `zerofoxtrotalpha-PartyUp-*` folder from `R2Northstar\packages\`.

## Using it

### Party page

Open it from any of these:
- **PartyUp > Party** in the lobby menu (this used to be Inbox)
- The **Party** button at the bottom of the main menu and the in-game pause menu
- `party menu` in the console

It has everything you'd otherwise type in chat:
- **Party:** create, invite (including **Invite All Recent** for your last party), ready up (I'm Ready / Not Ready, a green Ready or red Not Ready tag next to each member; the leader can only start once everyone is ready), host a private match, rejoin, leave. Quick chat shows on the in-match Party menu
- **People and Recent...:** a clickable list of your favorites, muted and blocked players and recent players; click someone to favorite, mute or block them (or undo it)
- **More...:** diagnostics, check for updates, key bind tips and every chat command
- **Settings:** follow leader, follow warning, Do Not Disturb, private party, sounds, compact chat, streamer mode, colorblind colors
- **Members:** click someone to make them leader, remove them, mute, favorite or block

The party leader types a name in the box at the top and clicks **Set Party Name**. Everything else is a click.

### Inviting friends

**Networks > Invite Friends** (or **Invite Friends** on the Party screen) opens your Steam friends list:
- Type in the **search box** to find someone by name.
- Order: playing Titanfall 2, online, in another game, away, offline. Use **Previous / Next** for more pages and **Refresh** to reload.
- Click a friend to send a Steam invite. If you're not in a party yet, one is created for you.

Your friend accepts from the Steam notification, from your name in their Steam friends list, or with `/p accept` in game.

**Recent: On** shows only people you've partied with recently, including recent players who aren't Steam friends, and **Invite All Recent** (or `/p inviterecent`) invites your whole last party.

### Following the leader

The party leader is whoever created the party. Whenever the leader joins a server, members join it too. Members in the middle of a match get an 8-second warning first. Type `/p stay` to stop following and `/p follow` to start again.

If you drop (connection lost, a crash to the menu), PartyUp puts you back on the leader's server. If you're kicked, banned, the server is full, or you left on purpose, it doesn't: press **Rejoin** when you're ready. When a match closes, you follow the leader to their next server. After a restart, PartyUp never joins a party or server on its own.

### Party chat

- **Lobby:** the chat box at the bottom is party chat. Its header shows the party, for example `#Party (2/8) UberEepy [Lead], Friend`.
- **In a match:** type `/p your message` in normal game chat. It goes only to your party, not to the server.

### Chat commands

| Command | What it does |
|---|---|
| `/p <message>` | Party chat |
| `/p help` | List every command |
| `/p accept` / `/p leave` | Join the party you were invited to / leave the party |
| `/p stay` / `/p follow` | Turn following the leader off / on (`/p follow` also retries after a pause) |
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
| `/p sync` | Get the mods the leader's match needs, then join |
| `/p letin` | Let in whoever asked to join from Discord |
| `/p keys` | How to bind party commands to keys |
| `/p manager` | Open the PartyUp Manager (0.3.0-testing.4 or newer) |
| `/p diag` | Diagnostics for bug reports (also shows hosting state) |
| `/p host` / `/p host stop` | Host a private match for the party through the Steam relay / stop hosting |
| `/p netcheck` | Can I host? (online, Steam relay available) |
| `/p update` | Check GitHub for a newer PartyUp |
| `/p invite` | Reminds you where Invite Friends is (Esc > Party > Invite Friends) |

Every `/p` command also works in the console as `party <command>`, for example `party ready`.

### Key bindings

Any party command can be bound to a key from the console (`~`):

```
bind F5 "party ready"
bind F6 "party ready"
bind F7 "party q 1"
bind F8 "party menu"
```


### Hosting a private match (native Steam P2P, no port forwarding)

The party leader presses **Private Match** in the lobby, or **Host Private Match** on the Party page (or types `/p host`). PartyUp hosts the match **through the Steam relay**: the game runs over Steam's network, so nobody needs port forwarding or router settings, and nobody sees anyone's IP. Party members are pulled into the match automatically.

- **Party members only.** Only people in your Steam party get through the relay, so there's no password, and the match isn't listed in the server browser.
- **Your loadouts come with you.** PartyUp remembers your loadouts from your own lobby and sends them to the host's server when you join (and after every map change). Open your own lobby once before joining so it has seen them.
- **Everyone readies up first.** Members press **I'm Ready** on the Party page (or `/p ready`). Until everyone has, the leader's **Server Browser** and **Private Match** are greyed out, and clicking them says who isn't ready. Only the leader can start.
- **Left the match?** Members get **>> Rejoin <leader>'s Match <<** on the Party page. The leader gets **>> Rejoin <server> <<** for 15 minutes after leaving a match, and the party follows; if it was the leader's own private match, it hosts a new one. `/p back` does the same.
- **Stop Hosting** (or `/p host stop`) turns the relay off and puts your server settings back. Hosting also turns off when your private match closes or you go to a public server.
- In the private match lobby the chat box is the match's chat; party chat is `/p <message>`.

Check that the relay works for you with **PartyUp → Party → More → Check My Network** (`/p netcheck`). If a join times out, **Party → More → Diagnostics** shows the relay packet counts: send them with your bug report.

## Console commands

```
party create | invite | accept | leave | follow 0/1 | say <msg> | menu | status
```


## Troubleshooting

| Problem | Fix |
|---|---|
| FlightCore: *"Plugin detected and install denied"* | Expected: FlightCore blocks all plugin mods. Use the PartyUp Manager, r2modman, or install by hand (see [Install](#install)). |
| Following the leader to a public server fails with *"the Steam relay didn't open"* | The leader's hosting was still on. Fixed in [1.6.2-beta.1](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/1.6.2-beta.1); on 1.6.1 the leader types `/p host stop`, then members press **Rejoin**. |
| In the private match lobby, party chat doesn't work, the Party page won't open, or picking a team does nothing | Known issues, planned for 1.6.2. For now, invite everyone before the leader starts the private match. |
| Opening the Scoreboard tab after a match drops you to the main menu | A Northstar scoreboard bug after free-for-all modes (Gun Game, Sticks and Stones) in a private match; as host it ends the match for everyone. Skip that tab after those modes. |
| Party screen says Steam isn't available | Start Steam and sign in before launching Titanfall 2, or use **Play** in the PartyUp Manager. You must own Titanfall 2 on Steam. |
| Your antivirus removes `PartyUpSteam.exe` | It's a new unsigned program, and some antivirus programs flag those. Allow it, or build it yourself from [`plugin/`](plugin/). |
| Members don't follow the leader | If PartyUp says you're missing mods, pick **Sync and Join** on the Party page. Otherwise type `/p follow`: it turns following on and retries after a pause. Following pauses when you leave the leader's server yourself, after 3 failed joins, and right after the leader changes. The server's name must be unique. |
| Shift+Tab doesn't open the Steam overlay | Steam only adds its overlay to games it starts itself. Use PartyUp's Invite Friends screen instead. |
| Northstar's Discord status is gone | **PartyUp Only** under Discord Status in Party Settings turns it off. Pick another choice and restart the game. If PartyUp is removed already, rename `R2Northstar\plugins\DiscordRPC.dll.off` back to `DiscordRPC.dll`. |
| A script error mentions `partyup` | Open an [issue](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/issues) with your newest log from `R2Northstar\logs\`. |

## Limits

- Teams are chosen by the server, so a client-side mod can't put party members on the same team.
- Following uses the exact server when the leader's game can identify it, and falls back to the server name when two servers share a name, map and mode.
- If the leader's server needs mods a member doesn't have, they stay behind until they pick **Sync and Join**. PartyUp can only get mods that are on Thunderstore, and mods with a plugin need a game restart.
- Up to 8 people per party.

## Roadmap

Coming next (each is its own release):
- **1.6.2: Private match fixes** (on beta first): party chat, the Party page and invites, and team selection in the private match lobby. The relay follow fix is already in [1.6.2-beta.1](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/1.6.2-beta.1).
- **1.7: Servers and comfort:** a PartyUp server picker with room for the whole party, a "wait for me" queue, party matchmaking, and a keybinds screen.
- **1.8: Steam, Discord and Spotify:** the Steam overlay under Northstar, Steam's own invite window, Steam rich presence, Discord presence and invites, and Spotify integration.
- **1.9: In-game:** a party HUD, AFK detection, scoreboard highlight, party markers, pings and callouts, a quick chat wheel and a Titanfall callout.
- **2.0: Party voice chat** through Steam, across servers.
- **PartyUp Manager:** the current Northstar player count, a Servers tab with populated servers and the mods each one needs (synced through the mod manager), and a mod manager for Thunderstore mods.
- **Planned, not scheduled: VR support** for when VR multiplayer is live in [Titanfall 2 VR](https://github.com/CircuitLord/CircuitLordVRModInstaller), CircuitLord's Northstar-based VR port.

The full list is in **[ROADMAP.md](ROADMAP.md)**. Ideas welcome: [open an issue](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/issues).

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

**Package:**
1. Build: `cargo build --release --target x86_64-pc-windows-gnu` in `plugin/`.
2. Copy `PartyUp.dll` to `package/plugins/`, and `PartyUpSteam.exe` to `package/bin/`.
3. Put `steam_api64.dll` from the Steamworks SDK (`redistributable_bin/win64`) in `package/bin/`.
4. Zip the *contents* of `package/`, so that `manifest.json` sits at the top level of the zip.

**Manager:** run `cargo build --release --target x86_64-pc-windows-gnu` in `installer/` and rename the exe to `PartyUp-Manager-<version>.exe`. Nothing is bundled into it; it downloads releases from GitHub.

For scripts, the installer also takes `PartyUp-Manager.exe /install | /update | /uninstall [/path "<Titanfall 2 folder>"] [/beta] [/quiet]`. `/update` installs the newest GitHub release (`/beta` or `/alpha` includes pre-releases). `/quiet` shows no windows, and the exit code is 0 on success. The version label shown in the window comes from `installer/label.txt`.

**Release:**
1. Raise the version in `package/manifest.json`, `mod.json`, and both `Cargo.toml` files.
2. Add a `CHANGELOG.md` entry.
3. Upload the zip to Thunderstore under team `zerofoxtrotalpha`.
4. Attach the zip to a GitHub release targeting the matching branch (see [docs/branches.md](docs/branches.md)). Manager releases are separate: tag `manager-<version>` and attach `PartyUp-Manager-<version>.exe`.

## Credits and license

MIT License, © 2026 David Vernon. See [LICENSE](LICENSE). Voice chat uses the [Opus](https://opus-codec.org) codec; its license is in [`package/THIRD-PARTY.txt`](package/THIRD-PARTY.txt).

`package/mods/ZeroFoxtrotAlpha.PartyUp/mod/scripts/vscripts/ui/menu_lobby.nut` is a modified copy of Northstar.Client's lobby menu (MIT, R2Northstar). Built with [rrplug](https://crates.io/crates/rrplug) and Valve's Steamworks SDK. Not affiliated with Respawn, EA, Valve or the Northstar team.
