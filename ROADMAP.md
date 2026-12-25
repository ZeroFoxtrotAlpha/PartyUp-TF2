# PartyUp Roadmap

Ideas and planned work for PartyUp. Nothing here is promised: it's a one-person project, and things move as time allows. Have an idea or want something prioritized? [Open an issue](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/issues).

Everything here is client-side: PartyUp never needs anything on the server. 1.7 to 2.0 are together in one Labs build, 1.7.0-labs.1, and move to alpha, beta and stable as they pass testing. A tick means it's in a build; what's marked 1.7.0-labs.1 still needs testing in the game.

## 1.6.2: private match fixes
On beta first, as [1.6.2-beta.1](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/1.6.2-beta.1) and later betas, then stable.
- [x] **Following the leader to a public server** when their private match hosting was left on ("the Steam relay didn't open") *(1.6.2-beta.1)*
- [x] **Party chat in the private match lobby:** party chat doesn't work in the ready room before the match starts. *(1.7.0-labs.1)*
- [x] **Party page and invites in the private match lobby:** the Party tab can't be opened there, so you can't invite anyone or reach party options. *(1.7.0-labs.1)*
- [x] **Team selection in the private match lobby:** Switch Teams does nothing in modes without two teams; it now says so. *(1.7.0-labs.1)*
- [x] **Chat on the private match team select and options screens:** the chat area in the bottom right of those screens doesn't show the chat, so you can't see or type messages there. *(1.7.0-labs.1)*
- [x] **Loadout changes made in a match are kept:** edits made during a private match are lost when you leave, and loadouts can revert on public servers too. *(1.6.2-alpha.1)*

## 1.7: Servers and comfort
- [x] **Server picker for the party:** the leader browses servers in a PartyUp list that shows free slots, and can pick only servers with room for the whole party. *(1.7.0-labs.1)*
- [x] **Party-size filter:** hide servers without room for your whole party *(part of the server picker)*. *(1.7.0-labs.1)*
- [x] **"Wait for me" queue:** if the leader's server is full, members wait in a queue and join as slots open. *(1.7.0-labs.1)*
- [x] **Party matchmaking:** "find a server for 4", which picks a populated server with room for everyone. *(1.7.0-labs.1)*
- [x] **Keybinds screen:** a Party section on the game's own Key Bindings page. *(1.7.0-labs.1)*
- [x] **Relay ping** shown on the Party page. *(1.7.0-labs.1)*
- [x] **Lobby chat panel like the original:** restyle the party chat panel at the bottom of the lobby to match Titanfall 2's own Network panel: a "PARTY | name" header, members in rows across the panel with a status icon, and the same fonts and spacing. *(1.7.0-labs.1)*
- [x] **Invite recents:** Invite to Party and **Invite All Recent** from People and Recent on the Party page, and a Recent toggle in Invite Friends that includes recent players who aren't Steam friends *(1.6.1)*
- [x] **Party page polish, part 1:** "(Steam relay)" dropped from **Host Private Match**; green Ready / red Not Ready tags on members *(1.6.1)*
- [x] **Narrower Members column** on the Party page, so it doesn't run behind the pilot *(1.6.1)*
- [x] **Party page polish, part 2:** Title Case for menu labels and ready notices *(1.6.1)*
- [ ] **Relay matches, more testing:** 3+ player parties, leaving and rejoining mid-game, leader hand-over while hosting.

## Parked for now
Known issues set aside for later; not scheduled for a release.
- [ ] **Scoreboard crash after free-for-all modes:** opening the Scoreboard tab on the post-game screen after Gun Game or Sticks and Stones in a private match crashes the menus back to the main menu. It's a bug in Northstar's scoreboard, which expects two teams; PartyUp will ship a safer copy of that screen. *(Known issue; until then, skip the Scoreboard tab after those modes.)*
- [ ] **Capture the Flag in private matches:** reported broken, possibly from custom modes or map mods. Needs a log from a CTF match. *(Known issue.)*

## 1.8: Steam, Discord and Spotify
- [ ] **Steam overlay (Shift+Tab):** make the overlay work when the game is launched through Northstar.
- [x] **Steam's own invite window:** Invite Friends in the menus opens Steam's friend picker over the game. *(1.7.0-labs.1)*
- [x] **Steam rich presence:** friends see your party size and match in Steam, and can join. *(1.7.0-labs.1)*
- [x] **Discord Rich Presence and invites:** shows your party as PartyUp Northstar, and friends can join from Discord. *(1.7.0-labs.1)*
- [x] **Spotify integration:** show the party what you're listening to, and share a Jam from the Party page. *(1.7.0-labs.1)*

## 1.9: In-game
- [x] **Party HUD:** small in-match list of party members: who's alive, and their titan's status. *(1.7.0-labs.1)*
- [x] **AFK detection:** marks idle members so the party doesn't drag them into a match. *(1.7.0-labs.1)*
- [x] **Party scoreboard highlight:** party members are highlighted on the scoreboard. *(1.7.0-labs.1)*
- [x] **Party markers:** a marker over party members on your team. *(1.7.0-labs.1)*
- [x] **Party pings and callouts:** party-only map pings or quick callouts ("Titan ready", "Need help"). *(1.7.0-labs.1)*
- [x] **Quick chat wheel:** party-only quick messages in a ring, with number keys. *(1.7.0-labs.1)*
- [x] **Titanfall callout:** a quick callout, shown only to the party, of where your titan is dropping. *(1.7.0-labs.1)*

## 2.0: Party voice chat
- [x] **Party voice chat:** voice chat that works across servers, through Steam networking. *(1.7.0-labs.1)*
- [x] **Voice Chat page:** choose the microphone and output, gain, volume, activation threshold with a live level, and Push to Talk, Always On, Muted or Off. *(1.7.0-labs.2)*

## Also in 1.7.0 Labs
- [x] **Sync and Join:** gets the mods the leader's server needs and joins without a restart, and the party sees who's missing what. *(1.7.0-labs.3)*
- [x] **Borderless** in the game's Video settings and **Audio Output** in its Audio settings. *(1.7.0-labs.3)*
- [x] **PartyUp's Discord status instead of Northstar's**, with the score, and Ask to Join answered on the Party page. *(1.7.0-labs.3)*

## VR support (planned, not scheduled)
For when VR multiplayer is live in [Titanfall 2 VR](https://github.com/CircuitLord/CircuitLordVRModInstaller), the VR port of Titanfall 2 by CircuitLord, built on Northstar (its multiplayer is in open beta now). No version number until then.
- [ ] **PartyUp in VR:** parties, invites, following the leader and party chat working in Titanfall 2 VR, with the Party page and Invite Friends usable in a headset.

## PartyUp Manager
The Windows app that installs and updates PartyUp. It has its own releases (`manager-<version>`), separate from the mod.
- [x] **Network tab for the Steam relay:** checks Steam and its relay network instead of UPnP and port forwarding, and cleans up the old UDP 37015 firewall rule *(manager 0.2.0)*
- [x] **Checklist Home:** Steam, EA App, Titanfall 2, Northstar, PartyUp and the manager, each OK, Missing or Update; **Install Everything / Update Everything** in one click; **Play** starts Steam and the EA app, then the game. Steam and the EA app are started, never installed *(manager 0.2.0)*
- [x] **Northstar setup:** install and update Northstar itself, so FlightCore isn't needed *(manager 0.2.0)*
- [x] **Mods tab:** the installed mods in your game folder and in each r2modman or Thunderstore Mod Manager profile, with version and on/off; profiles can install PartyUp and launch. Replaces the Thunderstore and FlightCore sections *(manager 0.2.0)*
- [x] **All Versions** on Versions, to install any PartyUp release, older ones included; going back to the stable manager from testing *(manager 0.2.0)*
- [x] **Tools → Folders:** choose the Titanfall 2 folder, and point to `steam.exe` or `EADesktop.exe` if they aren't found *(manager 0.2.0)*
- [x] **Self-update cleanup:** removes older copies of the manager from its folder on every start *(manager 0.2.0)*
- [x] Title Case across the manager's menus *(manager 0.2.0)*
- [x] **Check for Updates** on Home, and test builds no longer show as OK *(manager 0.2.1)*
- [x] **Join from the manager with PartyUp:** Join works while the game is open, the party follows, and the manager shows where you are *(manager 0.3.0, testing, with PartyUp 1.7.0-labs.2)*. Servers that need mods don't restart the game *(with 1.7.0-labs.3)*
- [ ] **Player counts:** the current number of Northstar players online (and servers up) on Home, and how many of your Steam friends are playing.
- [ ] **Servers tab:** a list of populated Northstar servers (players, map, mode, ping), with a way to start the game and join one. Each server shows the mods it needs, and once the Mods tab can install mods (from Thunderstore), joining installs or updates any you're missing first, so you're in sync with the server.
- [ ] **Mod manager:** browse, install, update, turn on or off, and remove Northstar mods from Thunderstore, in the game folder and in r2modman profiles, so one app covers Northstar, PartyUp and your mods.

## In every update
- **Controller support:** each new screen works with a controller as it's built.
- **Translations:** menu text still has to move into a string file; after that, each update adds its strings.

## Done
- [x] **1.6.1** *(Dec 22, 2026)*: following the leader to public servers ("Authentication Failed"), loadouts in the private lobby, staying connected when a private match starts, leave and rejoin edge cases, ready-up on Rejoin Last Match, only the leader starts, Invite Recents, and Party page polish.
- [x] **1.6.0** *(Dec 21, 2026, from the 1.5 Labs builds)*: private matches over native Steam P2P (the Steam relay: no port forwarding, IPs hidden, party members only, no passwords), loadouts that come with you, Rejoin Match for members and the leader, ready up before the leader starts, relay diagnostics, and an easier Party page and Invite Friends.
- [x] **Party page:** Networks > Inbox became a full Party page with actions, settings and member options *(1.4.0 alpha)*
- [x] **Better server identification:** follow the leader to the exact server they're on, not by server name, so servers with the same name can't send the party to the wrong place. *(1.3.0 beta; falls back to the name when it can't tell servers apart)*
- [x] ~~**Auto-rejoin:** if you disconnect or crash, PartyUp puts you back on the leader's server when you restart.~~ *(1.3.0 beta; removed in 1.6.1, so a restart never joins a server on its own. Use Rejoin or `/p back` instead.)*
- [x] **Mod check before following:** warns which mods a member is missing for the leader's server, with a link to get them. *(1.3.0 beta; lists the missing mods, doesn't install them)*
- [x] **Recent players:** a list of people you played with recently, with a quick invite. *(1.3.0 beta; Steam friends you've partied with, marked in Invite Friends)*
- [x] ~~**Saved groups:** save a friend group and invite them all at once.~~ *(1.3.0 beta; removed in 1.5.0-labs.3)*
- [x] **Join notifications:** a pop-up and sound when someone joins or leaves the party, or the leader switches servers. *(1.2.0 beta)*
- [x] **Ready up:** members mark themselves ready; the leader can only open the server browser or start a private match once everyone is ready. *(1.2.0 beta as a ready check; reworked in 1.5.0-labs.3)*
- [x] **Transfer leader:** `/p lead <name>` hands leadership to someone else on purpose. *(1.2.0 beta)*
- [x] **Kick member:** the leader can remove someone from the party. *(1.2.0 beta)*
- [x] **Party name and tag:** name your party; the tag shows in party chat and the HUD. *(1.2.0 beta)*
- [x] **Private / open parties:** open parties let friends of members join without an invite. *(1.2.0 beta)*
- [x] **Follow delay setting:** choose the mid-match warning time (0 to 30 seconds), or "join after this match ends". *(1.2.0 beta)*
- [x] Quick chat messages: `/p q <1-8>` (1.2.0 beta; the radial wheel is still planned)
- [x] ~~**Discord webhook:** posts "Party is on <server>, come join" to a Discord channel.~~ *(1.2.0 beta; removed in 1.5.0-labs.3)*
- [x] **Sound cues:** distinct sounds for party chat, invites, and following. *(1.2.0 beta)*
- [x] **Colorblind-friendly party colors** for chat and markers. *(1.2.0 beta)*
- [x] **Compact mode:** option to hide the party HUD and notifications while playing. *(1.2.0 beta)*
- [x] **Do Not Disturb:** block party invites, or only accept them from favorites. *(1.2.0 beta; favorites-only added in 1.2.1 beta)*
- [x] **Block list:** never receive party invites from certain people. *(1.2.0 beta)*
- [x] **Mute in party chat:** mute a member's party messages just for you. *(1.2.0 beta; saved since 1.2.1 beta)*
- [x] **Streamer mode:** hides friends' names and server names on screen. *(1.2.0 beta; party notices covered in 1.2.1 beta)*
- [x] **Diagnostics button:** one click copies a report (versions, Steam status, recent errors) for bug reports. *(1.2.0 beta; as `/p diag`)*
- [x] **Version mismatch warning:** warns when party members run different PartyUp versions. *(1.2.0 beta)*
- [x] **In-game update notice:** the party screen says when a newer PartyUp is out, and links to the download. It doesn't install anything. *(1.2.0 beta)*
- [x] Follow-the-leader fixes: no pull-back after leaving, clean leader changes, retry limit and crash cleanup (1.1.1 beta)
- [x] Setup that shows the installed version, can change the folder and updates from GitHub (1.1.1 beta)
- [x] In-game Invite Friends with search, and lobby party chat (1.1.0)
- [x] Steam parties, follow the leader, `/p` party chat (1.0; password sharing removed in 1.5.0-labs.3)
