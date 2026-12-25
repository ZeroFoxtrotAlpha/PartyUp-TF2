# PartyUp

Steam parties for Northstar. Invite your Steam friends from inside the game, and your party stays together from match to match: it follows the leader, chats, talks, and plays private matches together.

Client-side only: servers don't need it. The party leader can host a private match with no port forwarding.

![The lobby with the Party menu and party chat](https://raw.githubusercontent.com/ZeroFoxtrotAlpha/PartyUp-TF2/main/docs/images/1.7/lobby.jpg)

![Party page](https://raw.githubusercontent.com/ZeroFoxtrotAlpha/PartyUp-TF2/main/docs/images/1.7/party-page.jpg)

![Voice Chat page](https://raw.githubusercontent.com/ZeroFoxtrotAlpha/PartyUp-TF2/main/docs/images/1.7/voice-chat.jpg)

## Requirements

- Titanfall 2 **owned on Steam**, with Steam and the EA app installed and signed in
- Northstar installed
- Everyone in the party has PartyUp installed, on the same version

## Using it

**The Party page.** Open it from **Party** in the lobby menu, from **Party** at the bottom of the main menu, the pause menu and the private match lobby, or with a key. Your party shows as callsign cards. Click a free place to invite someone, or a member for more options.

**Inviting.** **Invite Friends** in the lobby menu opens Steam's own friend picker right over the game. **Invite Friends** on the Party page has the full list: whoever is in Titanfall 2 first, search, and people you've played with. Click someone to invite them; a party starts by itself. They can accept from Steam, or from the invite that comes up in the lobby.

**Following.** The leader picks the match and everyone follows. In the middle of a match you get a countdown first. If the server is full, you wait and join when a slot opens. If you leave on purpose or get kicked, you aren't pulled back: use **Rejoin**. After a restart, PartyUp never joins anything on its own.

**Finding a server.** **Find a Server** joins the busiest one with room for the whole party. **Browse Servers** lists them all.

**Servers with mods.** If the leader's server needs mods you don't have, **Sync and Join** gets them from Thunderstore, turns them on and joins, without a restart. The Party page shows who's missing some.

**Ready up.** The leader can start once everyone is ready. Members who are AFK don't hold up the party.

**Private matches.** **Host Private Match** runs on the leader's PC, for party members only, with no port forwarding. Everyone brings their own loadouts.

**Chat and voice.** The chat box in the lobby is party chat. In a match, use `/p your message` or the Party Chat key. For voice chat, set **Party Push to Talk** in the game's Key Bindings, or pick **Always On**. **Voice Chat** on the Party page has your microphone and output, gain, volume, activation threshold and a microphone test.

**Discord.** While you're in a party, Discord shows it as PartyUp Northstar, with your match, the score and your party's size. Friends who have the game open with PartyUp can ask to join from there, unless the party is private, and you let them in on the Party page. **Discord Status** in Party Settings has three choices: **Off**, **Next to Northstar's**, and **PartyUp Only**, which turns off Northstar's own Discord status. Before you remove PartyUp by hand, pick one of the others to get Northstar's back. The PartyUp Manager does that for you.

**Display and sound.** The game's Video page has **Borderless** in Display Mode, and its Audio page has **Audio Output**, to choose where you hear the game.

**In a match.** A small list shows your party. Teammates from your party have a marker, and you can ping things for each other. All of it can be turned off in **Party Settings**.

## Chat commands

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

## Key bindings

The game's **Controls > Mouse/Keyboard Bindings** page has a **PartyUp** section: the Party page, quick chat, party chat, push to talk, mute, ping, ready up and rejoin. Any other party command can be bound from the console, for example `bind F7 "party q 1"`.

## Limits

- Steam runs in a small helper program (`bin/PartyUpSteam.exe`) instead of inside the game, because connecting Steam inside Titanfall 2 freezes the menus. Some antivirus programs flag new unsigned programs; the source is on GitHub.
- The Steam overlay (Shift+Tab) only works when Steam starts the game itself. PartyUp has its own invite screen, so you don't need the overlay to invite.
- Markers, pings and Titan status are only shown between party members on the same team.
- Teams are chosen by the server, so a client-side mod can't put party members on the same team.
- Following uses the exact server when the leader's game can identify it, and falls back to the server name when two servers share a name, map and mode.
- If the leader's server needs mods a member doesn't have, they stay behind until they pick **Sync and Join**. PartyUp can only get mods that are on Thunderstore, and mods with a plugin need a game restart.
- Up to 8 people per party.

## Install

PartyUp includes a native plugin (a `.dll`). **FlightCore refuses to install any mod that contains a plugin**, so use one of these instead:

- **r2modman** or the **Thunderstore Mod Manager**: pick Northstar, search for PartyUp, and install. Both install plugins.
- **The PartyUp Manager** ([GitHub](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2#install)): installs and updates Northstar and PartyUp in one click, and starts the game.
- **By hand:** extract the zip into `Titanfall2/R2Northstar/packages/zerofoxtrotalpha-PartyUp-<version>/`, so `manifest.json` sits directly inside it.

You can keep launching the game from FlightCore after installing.

The package has a native plugin (`plugins/PartyUp.dll`), the Steam helper (`bin/PartyUpSteam.exe`) and Valve's Steamworks runtime (`bin/steam_api64.dll`). Voice chat uses the Opus codec; its license is in `THIRD-PARTY.txt`.
