<p align="center"><img src="docs/images/icon.png" width="160" alt="PartyUp icon"></p>

# PartyUp

**Steam parties for Titanfall 2 Northstar.** Invite your Steam friends from inside the game, and your party follows you to whatever server you join. The lobby's NETWORK chat box becomes party chat, and `/p` sends party chat from a match.

Client-side only: servers don't need it. The party leader can also host a private match over native Steam P2P, with no port forwarding.

**[⬇ Download the PartyUp Manager](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/manager-0.2.1)** · [Thunderstore](https://thunderstore.io/c/northstar/p/zerofoxtrotalpha/PartyUp/) · [Wiki](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/wiki) · [Changelog](package/CHANGELOG.md) · [Report a bug](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/issues)

> **You're on `manager-testing`, for unstable or experimental PartyUp Manager builds** (source in [`installer/`](installer/), [changelog](installer/CHANGELOG.md)). Newest: [Manager 0.3.0-testing.3](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/manager-0.3.0-testing.3). The stable manager is on [`manager-stable`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/manager-stable); get the mod from [`main`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/main) or a release.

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
- Up to **8 players** per party.

## Requirements

- Titanfall 2 **owned on Steam**, with Steam running. Launching from FlightCore is fine.
- Northstar installed.
- Everyone in the party has PartyUp installed.

## Release channels

PartyUp has two things that ship separately, each with its own branches and releases: **the mod**, and **the PartyUp Manager** (the Windows app that installs and updates it).

| Branch | What it is | Current release |
|---|---|---|
| [`main`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/main) | **Stable.** For everyone; the only channel on Thunderstore | [1.6.1](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/1.6.1) |
| [`beta`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/beta) | **Beta.** Should work, but isn't stable yet and may have bugs | [1.6.2-beta.1](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/1.6.2-beta.1) |
| [`alpha`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/alpha) | **Alpha.** Less aggressive test branch: newer features, lightly tested | [1.6.2-alpha.1](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/1.6.2-alpha.1) |
| [`labs`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/labs) | **Labs.** Experiments and invited playtests. May not work at all | [1.7.0-labs.2](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/1.7.0-labs.2) |
| [`manager-stable`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/manager-stable) | **Manager, stable.** Released PartyUp Manager versions | [Manager 0.2.1](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/manager-0.2.1) |
| [`manager-testing`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/manager-testing) | **Manager, testing.** Unstable or experimental manager builds | [Manager 0.3.0-testing.3](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/manager-0.3.0-testing.3) |

Pick your mod channel in the PartyUp Manager (Versions → PartyUp Channel). The manager updates itself from manager releases only; **Tools → Manager Updates** switches between Stable and Testing. Tags, file names and how work moves between branches: **[docs/branches.md](docs/branches.md)**.

## Install

> **FlightCore can't install PartyUp.** FlightCore refuses every mod that contains a plugin (a `.dll`), and PartyUp needs one to talk to Steam. Install it one of these ways, then keep launching from FlightCore as usual.

### Option 1: the PartyUp Manager (easiest)

1. Download `PartyUp-Manager-0.2.1.exe` from [Manager 0.2.1](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/manager-0.2.1).
2. Double-click it. If PartyUp isn't installed, it installs the newest build on your channel right away (Stable unless you change it, offering to close Titanfall 2 first).
3. If Windows says *"Windows protected your PC"*, click **More info → Run anyway**. The program isn't code-signed; its source is on the [`manager-stable`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/manager-stable/installer) branch.

The manager isn't tied to a PartyUp version. In 0.3.0 (testing):
- **Play**: always at the bottom left. Starts Steam and the EA app if they're closed, then Titanfall 2 with Northstar
- **Home**: installs and updates Northstar, PartyUp and the manager in one click, and shows who's online. While you play, it shows where you are and who's in your party (PartyUp 1.7)
- **Servers**: Northstar's servers, the mods each one needs, and **Join**. With PartyUp 1.7 it also works while the game is open, and your party follows
- **Mods**: your mods, and Thunderstore's Northstar mods to browse and install, for the game folder or an r2modman / Thunderstore Mod Manager profile
- **Versions**: your PartyUp channel (Stable, Beta, Alpha, Labs), and every release with what's new
- **Network**: **Check My Network**: can this PC host and join private matches
- **Tools**: folders, Northstar, install from a zip file, go back to the previous version, manager updates, uninstall
- **Labs & Bug Reports**: make a bug report zip (logs, mod list, versions, network check) and leave Labs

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
- **Party:** create, invite, ready up (I'm Ready / not ready, [READY] next to each member; the leader can only start once everyone is ready), host a private match, rejoin, leave. Quick chat shows on the in-match Party menu
- **People...:** a clickable list of your favorites, muted and blocked players and recent players; click someone to favorite, mute or block them (or undo it)
- **More...:** diagnostics, check for updates, key bind tips and every chat command
- **Settings:** follow leader, follow warning, Do Not Disturb, private party, auto-rejoin, sounds, compact chat, streamer mode, colorblind colors
- **Members:** click someone to make them leader, remove them, mute, favorite or block

The party leader types a name in the box at the top and clicks **Set Party Name**. Everything else is a click.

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
| `/p rejoin` | Rejoin your last party (happens automatically after a crash or restart) |
| `/p back` | Rejoin the match: members go to the leader's server; the leader goes back to the last match (within 15 minutes) and the party follows |
| `/p keys` | How to bind party commands to keys |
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
- **Everyone readies up first.** Members press **I'm Ready** on the Party page (or `/p ready`). Until everyone has, the leader's **Server Browser** and **Private Match** are greyed out, and clicking them says who isn't ready.
- **Left the match?** Members get **>> Rejoin <leader>'s Match <<** on the Party page. The leader gets **>> Rejoin <server> <<** for 15 minutes after leaving a match, and the party follows; if it was the leader's own private match, it hosts a new one. `/p back` does the same.
- **Stop Hosting** (or `/p host stop`) turns the relay off and puts your server settings back.
- In the private match lobby the chat box is the match's chat; party chat is `/p <message>`.

Check that the relay works for you with **PartyUp → Party → More → Check My Network** (`/p netcheck`). If a join times out, **Party → More → Diagnostics** shows the relay packet counts: send them with your bug report.

## Console commands

```
party create | invite | accept | leave | follow 0/1 | say <msg> | menu | status
```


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

Coming next (each is its own release):
- **1.7: Servers and comfort:** a PartyUp server picker with room for the whole party, a "wait for me" queue, party matchmaking, and a keybinds screen.
- **1.8: Steam, Discord and Spotify:** the Steam overlay under Northstar, Steam's own invite window, Steam rich presence, Discord presence and invites, and Spotify integration.
- **1.9: In-game:** a party HUD, AFK detection, scoreboard highlight, party markers, pings and callouts, a quick chat wheel and a Titanfall callout.
- **2.0: Party voice chat** through Steam, across servers.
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

**Manager:** run `cargo build --release --target x86_64-pc-windows-gnu` in `installer/` and rename the exe to `PartyUp-Manager-<version>.exe`. It downloads releases from GitHub; only its fonts, icons and the small join script ([`installer/join-mod/`](installer/join-mod/)) are built in. `cargo test` runs its tests, and `cargo run` opens the window on Linux with a test folder instead of a real PC (see `installer/src/sys.rs`).

For scripts, the installer also takes `PartyUp-Manager.exe /install | /update | /uninstall [/path "<Titanfall 2 folder>"] [/beta] [/quiet]`. `/update` installs the newest GitHub release (`/beta` or `/alpha` includes pre-releases). `/quiet` shows no windows, and the exit code is 0 on success.

**Release:**
1. Raise the version in `package/manifest.json`, `mod.json`, and both `Cargo.toml` files.
2. Add a `CHANGELOG.md` entry.
3. Upload the zip to Thunderstore under team `zerofoxtrotalpha`.
4. Attach the zip to a GitHub release targeting the matching branch (see [docs/branches.md](docs/branches.md)). Manager releases are separate: tag `manager-<version>` and attach `PartyUp-Manager-<version>.exe`.

## Credits and license

MIT License, © 2026 David Vernon. See [LICENSE](LICENSE).

`package/mods/ZeroFoxtrotAlpha.PartyUp/mod/scripts/vscripts/ui/menu_lobby.nut` is a modified copy of Northstar.Client's lobby menu (MIT, R2Northstar). The PartyUp Manager uses the fonts [Barlow](https://github.com/jpt/barlow) and [Chakra Petch](https://github.com/cadsondemak/Chakra-Petch) (SIL Open Font License) and icons from [Lucide](https://lucide.dev) (ISC); licenses are in `installer/assets/`. Built with [rrplug](https://crates.io/crates/rrplug) and Valve's Steamworks SDK. Not affiliated with Respawn, EA, Valve or the Northstar team.
