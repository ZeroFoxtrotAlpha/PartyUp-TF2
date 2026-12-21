# PartyUp

Steam parties for Northstar. Invite friends through Steam, and your party follows you to whatever server you join. Talk to the party from in-game chat with `/p`.

Client-side only. Servers don't need it, and there's nothing to host.

## Requirements

- Titanfall 2 **owned on Steam**, launched from Steam, with Steam running
- Everyone in the party has PartyUp installed

## Using it

**Party screen.** Open it from any of these:
- **Networks > Party** in the lobby menu (Networks > Invite Friends starts a party to invite into)
- The **Party** button at the bottom of the main menu and the in-game pause menu
- `party menu` in the console

**Inviting.** Pick *Create Party + Invite* (or type `/p invite`) to start a party, then open your Steam friends list, right-click a friend and pick **Invite to Game**. They can accept from the Steam notification, from your name in their friends list, or with `/p accept` in game.

**Following.** The party leader is the one who created the party. Whenever the leader joins a server, members join it too. Members in the middle of a match get an 8-second warning first. Type `/p stay` to stop following and `/p follow` to start again.

**Party chat.** Type `/p your message` in normal game chat. It goes only to your party, not to the server.

## Chat commands

| Command | What it does |
|---|---|
| `/p <message>` | Party chat |
| `/p invite` | Start a party (then invite from your Steam friends list) |
| `/p accept` | Join the party you were last invited to |
| `/p leave` | Leave the party |
| `/p stay` / `/p follow` | Turn following the leader off / on |

## Console commands

`party create | invite | accept | leave | follow 0/1 | sharepass <password> | say <msg> | menu | status`

`party sharepass <password>` (leader only) shares a server password with the party so members can follow you onto a password-protected server. `party sharepass` with no password stops sharing it.

## Limits

- The Steam overlay is kept out of the game (it can freeze the menus), so invites are sent from the Steam friends list, not an in-game overlay.

- Teams are chosen by the server, so a client-side mod can't put party members on the same team.
- Following works by server name. If two servers have exactly the same name, members may land on the wrong one.
- If the leader's server needs mods a member doesn't have, joining fails. Install those mods first, through FlightCore or the server browser.
- Up to 8 people per party.

## Install

Install from FlightCore's mod browser. To install by hand, extract the package into `R2Northstar/packages/zerofoxtrotalpha-PartyUp-1.0.2/`.

The package has a native plugin (`plugins/PartyUp.dll`) and Valve's Steamworks runtime (`bin/steam_api64.dll`).

## Building from source

- `plugin/`: the native Northstar plugin (Rust, built on [rrplug](https://crates.io/crates/rrplug)). See `plugin/BUILD.md`.
- `package/`: the Thunderstore package (manifest, icon, README, Squirrel mod).

To package: build `PartyUp.dll` into `package/plugins/`, put `steam_api64.dll` from the Steamworks SDK (`redistributable_bin/win64`) into `package/bin/`, then zip the *contents* of `package/`.

`package/mods/ZeroFoxtrotAlpha.PartyUp/mod/scripts/vscripts/ui/menu_lobby.nut` is a modified copy of Northstar.Client's lobby menu (MIT, R2Northstar).
