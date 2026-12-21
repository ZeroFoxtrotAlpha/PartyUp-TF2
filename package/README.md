# PartyUp

Steam parties for Northstar. Invite your Steam friends from inside the game, and your party follows you to whatever server you join. The lobby's NETWORK chat box becomes party chat, and `/p` sends party chat from a match.

Client-side only. Servers don't need it, and there's nothing to host.

![Invite Friends screen](https://raw.githubusercontent.com/ZeroFoxtrotAlpha/PartyUp-TF2/main/docs/images/invite-friends.png)

![Lobby party chat](https://raw.githubusercontent.com/ZeroFoxtrotAlpha/PartyUp-TF2/main/docs/images/party-chat.png)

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
| `/p help` | List every command |
| `/p accept` / `/p leave` | Join the party you were invited to / leave the party |
| `/p stay` / `/p follow` | Turn following the leader off / on (`/p follow` also retries after a pause) |
| `/p link` | Invite link (`steam://joinlobby/...`) friends can open while Northstar is running |
| `/p readycheck` / `/p ready` | Leader starts a ready check / answer it |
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
| `/p vote A \| B \| C` / `/p vote <number>` / `/p vote end` | Leader starts a vote; everyone answers; leader can end it |
| `/p group save <name>` / `invite <name>` / `delete <name>` / `list` | Save your party as a group and invite them all later |
| `/p mods share` / `/p mods` | Leader shares their mod list / compare yours with it |
| `/p rejoin` | Rejoin your last party (happens automatically after a crash or restart) |
| `/p keys` | How to bind party commands to keys |
| `/p diag` | Diagnostics for bug reports |
| `/p update` | Check GitHub for a newer PartyUp |
| `/p invite` | Reminds you where Invite Friends is (Esc > Party > Invite Friends) |

Every `/p` command also works in the console as `party <command>`, for example `party readycheck`.

## Key bindings

Any party command can be bound to a key from the console (`~`):

```
bind F5 "party readycheck"
bind F6 "party ready"
bind F7 "party q 1"
bind F8 "party menu"
```

## Console commands

`party create | invite | accept | leave | follow 0/1 | sharepass <password> | say <msg> | menu | status`

`party sharepass <password>` (leader only) shares a server password with the party so members can follow you onto a password-protected server. `party sharepass` with no password stops sharing it.

## Limits

- Steam runs in a small helper program (`bin/PartyUpSteam.exe`) instead of inside the game, because connecting Steam inside Titanfall 2 freezes the menus. Some antivirus programs flag new unsigned programs; the source is on GitHub.
- The Steam overlay (Shift+Tab) only works when Steam starts the game itself. PartyUp has its own invite screen, so you don't need the overlay to invite.
- Teams are chosen by the server, so a client-side mod can't put party members on the same team.
- Following uses the exact server when the leader's game can identify it, and falls back to the server name when two servers share a name, map and mode.
- If the leader's server needs mods a member doesn't have, joining fails. Install those mods first, through FlightCore or the server browser.
- Up to 8 people per party.

## Install

PartyUp includes a native plugin (a `.dll`). **FlightCore refuses to install any mod that contains a plugin**, so use one of these instead:

- **r2modman** or the **Thunderstore Mod Manager**: pick Northstar, search for PartyUp, and install. Both install plugins.
- **By hand:** download the zip from Thunderstore and extract it into `Titanfall2/R2Northstar/packages/zerofoxtrotalpha-PartyUp-1.4.0/`. The folder name must be `zerofoxtrotalpha-PartyUp-<version>`, and `manifest.json` must sit directly inside it.

You can keep launching the game from FlightCore after installing either way.

The package has a native plugin (`plugins/PartyUp.dll`), the Steam helper (`bin/PartyUpSteam.exe`) and Valve's Steamworks runtime (`bin/steam_api64.dll`).
