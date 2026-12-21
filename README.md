<p align="center"><img src="docs/images/icon.png" width="160" alt="PartyUp icon"></p>

# PartyUp

**Steam parties for Titanfall 2 Northstar.** Invite your Steam friends from inside the game, and your party follows you to whatever server you join. The lobby's NETWORK chat box becomes party chat, and `/p` sends party chat from a match.

Client-side only. Servers don't need it, and there's nothing to host.

**[⬇ Download the PartyUp Manager](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/manager-v0.1.0)** · [Thunderstore](https://thunderstore.io/c/northstar/p/zerofoxtrotalpha/PartyUp/) · [Changelog](package/CHANGELOG.md) · [Report a bug](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/issues)

> **You're on `labs`, for experiments and playtests. Things here may not work at all.** Current playtest: 1.5 private matches without port forwarding ([plan](docs/1.5-labs-playtest.md)). For the stable version use [`main`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/main).

## Screenshots

**Invite Friends:** your Steam friends list in the game, with search (friends' names blurred here).

![Invite Friends screen](docs/images/invite-friends.png)

**Lobby party chat:** the bottom chat box shows your party and carries party messages.

![Lobby party chat](docs/images/party-chat.png)

**Party screen:** create a party, invite friends, follow or leave.

![Party screen](docs/images/party-screen.png)

## Features

- **Invite Friends screen.** Your Steam friends list in the game, with a search box. Titanfall 2 players are listed first.
- **Follow the leader.** When the party leader joins a server, everyone in the party joins it too.
- **Party chat.** The lobby chat box is party chat, and `/p` works in matches. Only your party sees it.
- **Steam invites.** Friends accept from the Steam notification or your name in their friends list.
- **Password sharing.** The leader can share a server password so the party can follow onto private servers.
- Up to **8 players** per party.

## Requirements

- Titanfall 2 **owned on Steam**, with Steam running. Launching from FlightCore is fine.
- Northstar installed.
- Everyone in the party has PartyUp installed.

## Release channels

PartyUp has two things that ship separately, each with its own branches and releases: **the mod**, and **the PartyUp Manager** (the Windows app that installs and updates it).

| Branch | What it is | Current release |
|---|---|---|
| [`main`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/main) | **Stable.** For everyone; the only channel on Thunderstore | [1.1.0](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/1.1.0) |
| [`beta`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/beta) | **Beta.** Should work, but isn't stable yet and may have bugs | [1.1.1-beta](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/1.1.1-beta) |
| [`alpha`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/alpha) | **Alpha.** Less aggressive test branch: newer features, lightly tested | [1.4.0-Alpha](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/1.4.0-Alpha) |
| [`labs`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/labs) | **Labs.** Experiments and invited playtests. May not work at all | [1.5.0-labs.1](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/1.5.0-labs.1): private matches without port forwarding |
| [`manager-stable`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/manager-stable) | **Manager, stable.** Released PartyUp Manager versions | [Manager 0.1.0](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/manager-v0.1.0) |
| [`manager-testing`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/manager-testing) | **Manager, testing.** Unstable or experimental manager builds | None right now |

Pick your mod channel in the PartyUp Manager (Home → Channel). The manager updates itself from manager releases only; **Tools → Manager updates** switches between Stable and Testing. Tags, file names and how work moves between branches: **[docs/branches.md](docs/branches.md)**.

## Install

> **FlightCore can't install PartyUp.** FlightCore refuses every mod that contains a plugin (a `.dll`), and PartyUp needs one to talk to Steam. Install it one of these ways, then keep launching from FlightCore as usual.

### Option 1: the PartyUp Manager (easiest)

1. Download `PartyUp-Manager-<version>.exe` from the [newest manager release](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/manager-v0.1.0).
2. Double-click it. If PartyUp isn't installed, it installs the newest build on your channel right away (Stable unless you change it, offering to close Titanfall 2 first).
3. If Windows says *"Windows protected your PC"*, click **More info → Run anyway**. The program isn't code-signed; its source is on the [`manager-stable`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/manager-stable/installer) branch.

The manager is one window with tabs, and it isn't tied to a PartyUp version:
- **Home**: your Titanfall 2 folder, the installed version, your **channel** (Stable, Beta, Alpha, Labs), **Install / Update / Repair**, **Launch Northstar**
- **Versions**: the newest build on every channel, with what's new and one click to install any of them
- **Network**: **Check My Network** (UPnP, CGNAT, double NAT, IPv6) and **Allow hosting through Windows Firewall**
- **Tools**: PartyUp and log folders, install from a zip file, restore the previous version, change the folder, manager update track, uninstall
- **Labs & bug reports**: make a bug report zip (logs, mod list, versions, network check) and leave Labs

Installs keep a backup of the version you had and put it back if anything fails. It finds Titanfall 2 in Steam, the EA app or Origin, and keeps itself up to date. Closing the window closes the manager.

### Option 2: r2modman or Thunderstore Mod Manager

Pick **Northstar**, search for **PartyUp**, and install. Both managers install plugins.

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
- **Party:** create, invite, ready up (I'm Ready / not ready, cancel the check, [READY] next to each member), quick chat, party name, saved groups, leave
- **Groups and People...:** your saved groups, favorites, muted and blocked players; add or remove anyone by name
- **More...:** diagnostics, check for updates, Discord webhook, key bind tips and every chat command
- **Settings:** follow leader, follow warning, Do Not Disturb, private party, auto-rejoin, sounds, compact chat, streamer mode, colorblind colors, server password
- **Members:** click someone to make them leader, remove them, mute, favorite or block

The text box at the top is for the party name, a group name or a server password.

### Inviting friends

**Networks > Invite Friends** (or **Invite Friends** on the Party screen) opens your Steam friends list:
- Type in the **search box** to find someone by name.
- Order: playing Titanfall 2, online, in another game, away, offline. Use **Previous / Next** for more pages and **Refresh** to reload.
- Click a friend to send a Steam invite. If you're not in a party yet, one is created for you.

Your friend accepts from the Steam notification, from your name in their Steam friends list, or with `/p accept` in game.

### Following the leader

The party leader is whoever created the party. Whenever the leader joins a server, members join it too. Members in the middle of a match get an 8-second warning first. Type `/p stay` to stop following and `/p follow` to start again.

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
| `/p readycheck` / `/p ready` / `/p unready` | Leader starts a ready check / mark yourself ready / take it back |
| `/p readycheck cancel` | Leader cancels the ready check |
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
| `/p webhook <url>` / `off` | Post your party's server to a Discord channel when you lead |
| `/p group save <name>` / `invite <name>` / `delete <name>` / `list` | Save your party as a group and invite them all later |
| `/p rejoin` | Rejoin your last party (happens automatically after a crash or restart) |
| `/p keys` | How to bind party commands to keys |
| `/p diag` | Diagnostics for bug reports (also shows hosting state) |
| `/p host` / `/p host relay` / `/p host stop` | Host a private match for the party (UPnP, then Steam relay) / relay only / stop |
| `/p netcheck` | Can I host? UPnP, CGNAT, double NAT, IPv6, Steam relay |
| `/p update` | Check GitHub for a newer PartyUp |
| `/p invite` | Reminds you where Invite Friends is (Esc > Party > Invite Friends) |

Every `/p` command also works in the console as `party <command>`, for example `party readycheck`.

### Key bindings

Any party command can be bound to a key from the console (`~`):

```
bind F5 "party readycheck"
bind F6 "party ready"
bind F7 "party q 1"
bind F8 "party menu"
```


### Hosting a private match (no port forwarding)

The party leader presses **Private Match** in the lobby, or **Host Private Match** on the Party page (or types `/p host`). PartyUp then:
1. **Runs a UPnP self-check.** If your router opens UDP 37015 automatically, the private match is hosted like any normal Northstar server: it shows in the server browser, everyone signs in normally, and loadouts are kept.
2. **Falls back to the Steam relay** if UPnP isn't possible (UPnP off, CGNAT, double NAT). It tells you why, then carries the game over Steam's network, so nobody needs port forwarding and nobody sees anyone's IP. Party members' loadouts reset for that match, because they connect directly instead of through Northstar's sign-in.

Party members follow you into the private match automatically either way. PartyUp locks the match with a **random password** it makes for each session, shares it with your party through Steam, and clears it when you stop hosting, so strangers can't join from the server browser. `/p host relay` (or **Host Through Steam Relay Only**) skips UPnP, and `/p host stop` (or **Stop Hosting**) closes the port and turns the relay off. In the private match lobby the chat box is the match's chat; party chat is `/p <message>`.

Not sure what your network supports? Press **Check My Network** in the PartyUp Manager (it can also add the Windows Firewall rule for hosting), use **PartyUp → Party → More → Check My Network** in game (`/p netcheck`), or run `PartyUp-HostTest.exe` from the releases.

## Console commands

```
party create | invite | accept | leave | follow 0/1 | sharepass <password> | say <msg> | menu | status
```

`party sharepass <password>` (leader only) shares a server password with the party so members can follow you onto a password-protected server. `party sharepass` with no password stops sharing it.

## Troubleshooting

| Problem | Fix |
|---|---|
| FlightCore: *"Plugin detected and install denied"* | Expected: FlightCore blocks all plugin mods. Use the installer, r2modman, or install by hand (see [Install](#install)). |
| Party screen says Steam isn't available | Start Steam and sign in before launching Titanfall 2. You must own Titanfall 2 on Steam. |
| Your antivirus removes `PartyUpSteam.exe` | It's a new unsigned program, and some antivirus programs flag those. Allow it, or build it yourself from [`plugin/`](plugin/). |
| Members don't follow the leader | If PartyUp says you're missing mods, install them (or join the server once from the browser), then type `/p follow`. Otherwise type `/p follow`: it turns following on and retries after a pause. Following pauses when you leave the leader's server yourself, after 3 failed joins, and right after the leader changes. The leader's server must not need mods the member lacks, and its name must be unique. |
| Shift+Tab doesn't open the Steam overlay | Steam only adds its overlay to games it starts itself. Use PartyUp's Invite Friends screen instead. |
| A script error mentions `partyup` | Open an [issue](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/issues) with your newest log from `R2Northstar\logs\`. |

## Limits

- Teams are chosen by the server, so a client-side mod can't put party members on the same team.
- Following uses the exact server when the leader's game can identify it, and falls back to the server name when two servers share a name, map and mode.
- If the leader's server needs mods a member doesn't have, joining fails. Install those mods first, through FlightCore or the server browser.
- Up to 8 people per party.

## Roadmap

Coming next:
- **Better server identification:** follow the exact server, not its name.
- **Better private matches** through Steam lobbies.
- **Team sync** with party-aware servers.

Plus quick wins like a party HUD, ready check and join notifications. The full list, about 60 ideas grouped by area, is in **[ROADMAP.md](ROADMAP.md)**. Ideas welcome: [open an issue](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/issues).

## How it works

Connecting to Steam inside Titanfall 2's own process freezes the game's menus. So PartyUp keeps Steam in a separate helper program:

```
Squirrel scripts (menus, chat)  <->  PartyUp.dll (Northstar plugin)  <->  PartyUpSteam.exe  <->  Steam
```

- **`PartyUp.dll`** is loaded by Northstar. It starts the helper, talks to it over stdin/stdout, and exposes `PartyUp_*` functions to the game's scripts.
- **`PartyUpSteam.exe`** holds the Steam connection. A party is a friends-only Steam lobby; the lobby carries the leader's server and party chat. The helper also reads your friends list and sends invites. It exits when the game closes.
- **`steam_api64.dll`** is Valve's Steamworks runtime.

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

**Manager:** run `cargo build --release --target x86_64-pc-windows-gnu` in `installer/` and rename the exe to `PartyUp-Manager-<version>.exe`. Nothing is bundled into it; it downloads releases from GitHub.

For scripts, the installer also takes `PartyUp-Manager.exe /install | /update | /uninstall [/path "<Titanfall 2 folder>"] [/beta] [/quiet]`. `/update` installs the newest GitHub release (`/beta` or `/alpha` includes pre-releases). `/quiet` shows no windows, and the exit code is 0 on success. The version label shown in the window comes from `installer/label.txt`.

**Release:**
1. Raise the version in `package/manifest.json`, `mod.json`, and both `Cargo.toml` files.
2. Add a `CHANGELOG.md` entry.
3. Upload the zip to Thunderstore under team `zerofoxtrotalpha`.
4. Attach the zip to a GitHub release targeting the matching branch (see [docs/branches.md](docs/branches.md)). Manager releases are separate: tag `manager-v<version>` and attach `PartyUp-Manager-<version>.exe`.

## Credits and license

MIT License, © 2026 David Vernon. See [LICENSE](LICENSE).

`package/mods/ZeroFoxtrotAlpha.PartyUp/mod/scripts/vscripts/ui/menu_lobby.nut` is a modified copy of Northstar.Client's lobby menu (MIT, R2Northstar). Built with [rrplug](https://crates.io/crates/rrplug) and Valve's Steamworks SDK. Not affiliated with Respawn, EA, Valve or the Northstar team.
