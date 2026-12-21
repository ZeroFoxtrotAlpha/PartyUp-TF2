# PartyUp

Steam parties for Northstar. Invite your Steam friends from inside the game, and your party follows you to whatever server you join. The lobby's NETWORK chat box becomes party chat, and `/p` sends party chat from a match.

Client-side only. Servers don't need it, and there's nothing to host.

## Requirements

- Titanfall 2 **owned on Steam**, with Steam running (launching from FlightCore is fine)
- Everyone in the party has PartyUp installed

## Using it

**Party screen.** Open it from any of these:
- **Networks > Party** in the lobby menu
- The **Party** button at the bottom of the main menu and the in-game pause menu
- `party menu` in the console

From the Party screen you can **Create Party**, **Invite Friends**, follow or stop following the leader, and **Leave Party**.

**Inviting.** **Networks > Invite Friends** (or **Invite Friends** on the Party screen) opens your Steam friends list in the game:
- Type in the **search box** to find a friend by name.
- Friends playing Titanfall 2 are listed first, then online, away and offline friends. Use **Previous / Next** for more pages and **Refresh** to reload.
- Click a friend to send a Steam invite. If you're not in a party yet, one is created for you.

Your friend gets the invite in Steam and can accept from the Steam notification, from your name in their friends list, or with `/p accept` in game.

**Following.** The party leader is the one who created the party. Whenever the leader joins a server, members join it too. Members in the middle of a match get an 8-second warning first. Type `/p stay` to stop following and `/p follow` to start again.

**Party chat.**
- In the lobby, the chat box at the bottom is party chat. Its header shows the party, for example `#Party (2/8) UberEepy [Lead], Friend`.
- In a match, type `/p your message` in normal game chat. It goes only to your party, not to the server.

## Chat commands

| Command | What it does |
|---|---|
| `/p <message>` | Party chat |
| `/p accept` | Join the party you were last invited to |
| `/p leave` | Leave the party |
| `/p stay` / `/p follow` | Turn following the leader off / on |
| `/p invite` | Reminds you where Invite Friends is (Esc > Party > Invite Friends) |

## Console commands

`party create | invite | accept | leave | follow 0/1 | sharepass <password> | say <msg> | menu | status`

`party sharepass <password>` (leader only) shares a server password with the party so members can follow you onto a password-protected server. `party sharepass` with no password stops sharing it.

## Limits

- Steam runs in a small helper program (`bin/PartyUpSteam.exe`) instead of inside the game, because connecting Steam inside Titanfall 2 freezes the menus. Some antivirus programs flag new unsigned programs; the source is on GitHub.
- The Steam overlay (Shift+Tab) only works when Steam starts the game itself. PartyUp has its own invite screen, so you don't need the overlay to invite.
- Teams are chosen by the server, so a client-side mod can't put party members on the same team.
- Following works by server name. If two servers have exactly the same name, members may land on the wrong one.
- If the leader's server needs mods a member doesn't have, joining fails. Install those mods first, through FlightCore or the server browser.
- Up to 8 people per party.

## Install

PartyUp includes a native plugin (a `.dll`). **FlightCore refuses to install any mod that contains a plugin**, so use one of these instead:

- **PartyUp-Setup.exe** from [GitHub Releases](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases): double-click it and pick **Install** or **Uninstall**. It finds Titanfall 2 through Steam; if it can't, or the install fails, it lets you choose the folder. Updating is the same as installing: it removes the old version first.
- **r2modman** or the **Thunderstore Mod Manager**: pick Northstar, search for PartyUp, and install. Both install plugins.
- **By hand:** download the zip from Thunderstore and extract it into `Titanfall2/R2Northstar/packages/zerofoxtrotalpha-PartyUp-1.1.0/`. The folder name must be `zerofoxtrotalpha-PartyUp-<version>`, and `manifest.json` must sit directly inside it.

You can keep launching the game from FlightCore after installing either way. Close Titanfall 2 before installing or uninstalling.

The package has a native plugin (`plugins/PartyUp.dll`), the Steam helper (`bin/PartyUpSteam.exe`) and Valve's Steamworks runtime (`bin/steam_api64.dll`).

## Building from source

- `plugin/`: the native Northstar plugin (Rust, built on [rrplug](https://crates.io/crates/rrplug)). See `plugin/BUILD.md`.
- `package/`: the Thunderstore package (manifest, icon, README, Squirrel mod).

To package: `cargo build --release --target x86_64-pc-windows-gnu` in `plugin/`, then copy `PartyUp.dll` into `package/plugins/` and `PartyUpSteam.exe` into `package/bin/`. Put `steam_api64.dll` from the Steamworks SDK (`redistributable_bin/win64`) into `package/bin/`, then zip the *contents* of `package/`.

- `plugin/src/lib.rs`: the plugin loaded by Northstar. It starts the helper and exposes `PartyUp_*` functions to Squirrel.
- `plugin/src/bin/PartyUpSteam.rs`: the Steam helper program (party lobby, invites, friends list, chat), talking to the plugin over stdin/stdout.
- `package/mods/.../ui/partyup_invite.nut` and `resource/ui/menus/partyup_invite.menu`: the Invite Friends screen.
- `installer/`: PartyUp-Setup.exe. Copy the package zip to `installer/PartyUp.zip`, then `cargo build --release --target x86_64-pc-windows-gnu`; the zip is built into the exe. For scripts: `PartyUp-Setup.exe /install | /uninstall [/path "<Titanfall 2 folder>"] [/quiet]`.

`package/mods/ZeroFoxtrotAlpha.PartyUp/mod/scripts/vscripts/ui/menu_lobby.nut` is a modified copy of Northstar.Client's lobby menu (MIT, R2Northstar).
