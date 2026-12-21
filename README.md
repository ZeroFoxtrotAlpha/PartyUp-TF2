<p align="center"><img src="docs/images/icon.png" width="160" alt="PartyUp icon"></p>

# PartyUp

**Steam parties for Titanfall 2 Northstar.** Invite your Steam friends from inside the game, and your party follows you to whatever server you join. The lobby's NETWORK chat box becomes party chat, and `/p` sends party chat from a match.

Client-side only. Servers don't need it, and there's nothing to host.

**[⬇ Download PartyUp-Setup.exe](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/latest)** · [Thunderstore](https://thunderstore.io/c/northstar/p/zerofoxtrotalpha/PartyUp/) · [Changelog](package/CHANGELOG.md) · [Report a bug](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/issues)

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

## Install

> **FlightCore can't install PartyUp.** FlightCore refuses every mod that contains a plugin (a `.dll`), and PartyUp needs one to talk to Steam. Install it one of these ways, then keep launching from FlightCore as usual.

Close Titanfall 2 first.

### Option 1: PartyUp-Setup.exe (easiest)

1. Download `PartyUp-Setup-<version>.exe` from [Releases](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/latest).
2. Double-click it and press **Install**.
3. If Windows says *"Windows protected your PC"*, click **More info → Run anyway**. The program isn't code-signed, and its source is in [`installer/`](installer/).

The setup window shows your Titanfall 2 folder and the installed PartyUp version, and lets you:
- **Install / Update** to the version built into the setup (old versions are removed first)
- **Check online for updates**: download the newest release, or the newest beta, straight from GitHub
- **Change Titanfall 2 folder**: it finds Titanfall 2 through Steam (all library drives) and remembers your choice
- **Uninstall**

If something fails, you can try again or pick another folder.

### Option 2: r2modman or Thunderstore Mod Manager

Pick **Northstar**, search for **PartyUp**, and install. Both managers install plugins.

### Option 3: By hand

Download the zip from [Thunderstore](https://thunderstore.io/c/northstar/p/zerofoxtrotalpha/PartyUp/) or [Releases](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/latest). Extract it into:

```
Titanfall2\R2Northstar\packages\zerofoxtrotalpha-PartyUp-<version>\
```

The folder name must match exactly, and `manifest.json` must sit directly inside it. Delete any older `zerofoxtrotalpha-PartyUp-*` folder.

### Uninstall

Run `PartyUp-Setup.exe` and press **Uninstall**, or delete the `zerofoxtrotalpha-PartyUp-*` folder from `R2Northstar\packages\`.

## Using it

### Party screen

Open it from any of these:
- **Networks > Party** in the lobby menu
- The **Party** button at the bottom of the main menu and the in-game pause menu
- `party menu` in the console

From there: **Create Party**, **Invite Friends**, follow or stop following the leader, and **Leave Party**.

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
| `/p accept` | Join the party you were last invited to |
| `/p leave` | Leave the party |
| `/p stay` / `/p follow` | Turn following the leader off / on |
| `/p invite` | Shows where Invite Friends is (Esc > Party > Invite Friends) |
| `/p help` | List the commands |

### Console commands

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
| Members don't follow the leader | Type `/p follow`: it turns following on and retries after a pause. Following pauses when you leave the leader's server yourself, after 3 failed joins, and right after the leader changes. The leader's server must not need mods the member lacks, and its name must be unique. |
| Shift+Tab doesn't open the Steam overlay | Steam only adds its overlay to games it starts itself. Use PartyUp's Invite Friends screen instead. |
| A script error mentions `partyup` | Open an [issue](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/issues) with your newest log from `R2Northstar\logs\`. |

## Limits

- Teams are chosen by the server, so a client-side mod can't put party members on the same team.
- Following works by server name. If two servers have exactly the same name, members may land on the wrong one.
- If the leader's server needs mods a member doesn't have, joining fails. Install those mods first, through FlightCore or the server browser.
- Up to 8 people per party.

## Roadmap

Planned work. Nothing here is promised; it's a one-person project.

### Next up
- [ ] **Better server identification:** follow the leader to the exact server they're on, not by server name, so servers with the same name can't send the party to the wrong place.
- [ ] **Better private matches with Steam lobbies:** set up private matches through your Steam party instead of passwords and server names. The leader picks the mode and map, and the party joins together.
- [ ] **Team sync:** put party members on the same team where possible. This needs the server's help, so it would likely be an optional server-side add-on that party-aware servers can run.

### Quick wins
- [ ] **Party HUD:** small in-match list of party members: who's alive, and their titan's status.
- [ ] **Join notifications:** a pop-up and sound when someone joins or leaves the party, or the leader switches servers.
- [ ] **Ready check:** the leader asks "ready?", and members answer with one key before the party jumps to a new server.
- [ ] **Transfer leader:** `/p lead <name>` hands leadership to someone else on purpose.
- [ ] **Kick member:** the leader can remove someone from the party.
- [ ] **Steam rich presence:** friends see "In a PartyUp party (3/8) on <server>" in Steam, with a join button.

### Bigger features
- [ ] **Auto-rejoin:** if you disconnect or crash, PartyUp puts you back on the leader's server when you restart.
- [ ] **Server picker for the party:** the leader browses servers in a PartyUp list that shows free slots, and can pick only servers with room for the whole party.
- [ ] **Party pings and callouts:** party-only map pings or quick callouts ("Titan ready", "Need help").
- [ ] **Recent players:** a list of people you played with recently, with a quick invite.
- [ ] **Saved groups:** save a friend group ("Friday squad") and invite them all at once.
- [ ] **Party matchmaking:** "find a server for 4", which picks a populated server with room for everyone.
- [ ] **Party voice chat:** voice chat that works across servers, through Steam networking.
- [ ] **Spectate a party member:** watch a party member's match while you wait for a slot (needs server support).

### Steam and install
- [ ] **PartyUp Lite for FlightCore:** a version with no plugin (no `.dll`) that FlightCore can install directly.
- [ ] **Steam's own invite window:** Steam's *"Choose Friend to Invite"* window as well as PartyUp's in-game list.
- [ ] **Steam overlay (Shift+Tab):** make the overlay work when the game is launched through Northstar.

### Done
- [x] Follow-the-leader fixes: no pull-back after leaving, clean leader changes, retry limit and crash cleanup (1.1.1 beta)
- [x] Setup that shows the installed version, can change the folder and updates from GitHub (1.1.1 beta)
- [x] In-game Invite Friends with search, and lobby party chat (1.1.0)

Ideas or requests? [Open an issue](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/issues).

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
| [`installer/`](installer/) | `PartyUp-Setup.exe`. The package zip is built into the exe. |

**Package:**
1. Build: `cargo build --release --target x86_64-pc-windows-gnu` in `plugin/`.
2. Copy `PartyUp.dll` to `package/plugins/`, and `PartyUpSteam.exe` to `package/bin/`.
3. Put `steam_api64.dll` from the Steamworks SDK (`redistributable_bin/win64`) in `package/bin/`.
4. Zip the *contents* of `package/`, so that `manifest.json` sits at the top level of the zip.

**Installer:** copy that zip to `installer/PartyUp.zip`, then run `cargo build --release --target x86_64-pc-windows-gnu` in `installer/`.

For scripts, the installer also takes `PartyUp-Setup.exe /install | /update | /uninstall [/path "<Titanfall 2 folder>"] [/beta] [/quiet]`. `/update` installs the newest GitHub release (`/beta` includes pre-releases). `/quiet` shows no windows, and the exit code is 0 on success. The version label shown in the window comes from `installer/label.txt`.

**Release:**
1. Raise the version in `package/manifest.json`, `mod.json`, and both `Cargo.toml` files.
2. Add a `CHANGELOG.md` entry.
3. Upload the zip to Thunderstore under team `zerofoxtrotalpha`.
4. Attach the zip and the installer to a GitHub release.

## Credits and license

MIT License, © 2026 David Vernon. See [LICENSE](LICENSE).

`package/mods/ZeroFoxtrotAlpha.PartyUp/mod/scripts/vscripts/ui/menu_lobby.nut` is a modified copy of Northstar.Client's lobby menu (MIT, R2Northstar). Built with [rrplug](https://crates.io/crates/rrplug) and Valve's Steamworks SDK. Not affiliated with Respawn, EA, Valve or the Northstar team.
