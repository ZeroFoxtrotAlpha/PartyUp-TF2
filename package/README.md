# PartyUp

Steam parties for Northstar. Invite your Steam friends from inside the game, and your party follows you to whatever server you join. The lobby's NETWORK chat box becomes party chat, and `/p` sends party chat from a match.

Client-side only: servers don't need it. The party leader can also host a private match over native Steam P2P, with no port forwarding.

![Party page](https://raw.githubusercontent.com/ZeroFoxtrotAlpha/PartyUp-TF2/main/docs/images/party-screen.png)

![Invite Friends screen](https://raw.githubusercontent.com/ZeroFoxtrotAlpha/PartyUp-TF2/main/docs/images/invite-friends.png)

![Lobby party chat](https://raw.githubusercontent.com/ZeroFoxtrotAlpha/PartyUp-TF2/main/docs/images/party-chat.png)

## Requirements

- Titanfall 2 **owned on Steam**, with Steam and the EA app installed and signed in
- Northstar installed
- Everyone in the party has PartyUp installed, on the same version

## Using it

**Party screen.** Open it from any of these:
- **PartyUp > Party** in the lobby menu
- The **Party** button at the bottom of the main menu and the in-game pause menu
- `party menu` in the console

From the Party screen you can **Create Party**, **Invite Friends** (or **Invite All Recent** for your last party), ready up, host a private match, rejoin, change settings, and **Leave Party**. Each member shows a green **Ready** or red **Not Ready** tag.

**Inviting.** **Networks > Invite Friends** (or **Invite Friends** on the Party screen) opens your Steam friends list in the game:
- Type in the **search box** to find a friend by name.
- Friends playing Titanfall 2 are listed first, then online, away and offline friends. Use **Previous / Next** for more pages and **Refresh** to reload.
- Click a friend to send a Steam invite. If you're not in a party yet, one is created for you.

Your friend gets the invite in Steam and can accept from the Steam notification, from your name in their friends list, or with `/p accept` in game.

**Following.** The party leader is the one who created the party. Whenever the leader joins a server, members join it too. Members in the middle of a match get an 8-second warning first. Type `/p stay` to stop following and `/p follow` to start again. If you drop, PartyUp puts you back on the leader's server; if you're kicked or leave on purpose, press **Rejoin** when you're ready. After a restart, PartyUp never joins a party or server on its own.

**Private matches.** The leader presses **Private Match** (or **Host Private Match** on the Party page) once everyone is ready. It runs over native Steam P2P: no port forwarding, party members only, and your loadouts come with you.

**Party chat.**
- In the lobby, the chat box at the bottom is party chat. Its header shows the party and who's ready.
- In a match, type `/p your message` in normal game chat. It goes only to your party, not to the server.

## Chat commands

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
| `/p keys` | How to bind party commands to keys |
| `/p diag` | Diagnostics for bug reports (also shows hosting state) |
| `/p host` / `/p host stop` | Host a private match for the party through the Steam relay / stop hosting |
| `/p netcheck` | Can I host? (online, Steam relay available) |
| `/p update` | Check GitHub for a newer PartyUp |
| `/p invite` | Reminds you where Invite Friends is (Esc > Party > Invite Friends) |

Every `/p` command also works in the console as `party <command>`, for example `party ready`.

## Key bindings

Any party command can be bound to a key from the console (`~`):

```
bind F6 "party ready"
bind F7 "party q 1"
bind F8 "party menu"
```

## Console commands

`party create | invite | accept | leave | follow 0/1 | say <msg> | menu | status`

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
- **The PartyUp Manager** ([GitHub](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2#install)): installs and updates Northstar and PartyUp in one click, and starts the game.
- **By hand:** extract the zip into `Titanfall2/R2Northstar/packages/zerofoxtrotalpha-PartyUp-<version>/`, so `manifest.json` sits directly inside it.

You can keep launching the game from FlightCore after installing.

The package has a native plugin (`plugins/PartyUp.dll`), the Steam helper (`bin/PartyUpSteam.exe`) and Valve's Steamworks runtime (`bin/steam_api64.dll`).
