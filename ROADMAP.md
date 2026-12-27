# PartyUp Roadmap

Ideas and planned work for PartyUp. Nothing here is promised: it's a one-person project, and things move as time allows. Have an idea or want something prioritized? [Open an issue](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/issues).

Everything here is client-side: PartyUp never needs anything on the server.

| Version | What it brings | Where it stands |
|---|---|---|
| **PartyUp 1.7.0, Manager 0.3.0** | Parties, voice chat, private matches and a Windows app that sets it all up | **Stable.** This is the one to get |
| **PartyUp 1.8.0, Manager 0.4.0** | Split screen, Frontier Defense, controllers, Linux and SteamOS, easy install and uninstall | **Planned for January 10, 2027.** In testing until then |
| **1.9.0** | Campaign co-op, AI enemies, the manager in the Steam store | Next |
| **2.0.0** | VR support, VR multiplayer and co-op, devices with an ARM processor | After CircuitLord's next version of Titanfall 2 VR |

1.9.0 and 2.0.0 have no date.

## What changed in the plan, and why
- **1.8.0 is planned for January 10, 2027.** A first try on a real Steam Deck found problems that our tests hadn't. The time until then is for fixing them and for testing with real friends, controllers and devices.
- **New versions will be closed source,** starting with the next test build. PartyUp is free, and everything up to 1.8.0-labs.1 and Manager 0.4.0-testing.1 stays open source under MIT. What that means is under [License and Source](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/wiki/License-and-Source).
- **New versions won't be on Thunderstore.** Mod managers leave out PartyUp's plugin or don't install it, so it never worked fully from there. You get it with the PartyUp Manager or from GitHub. PartyUp still gets other people's mods from Thunderstore.
- **Split screen needs a controller for each player for now.** Mouse and keyboard next to a controller wasn't reliable enough.
- **1.7.1 became part of 1.8.0, and so did Frontier Defense and Linux.** They were finished together, so it's one update instead of several.
- **Split screen is new.** With it, friends on the same couch can play along, too.
- **VR support, ARM and the Steam Frame moved to 2.0.0.** VR support waits for the next version of Titanfall 2 VR, as you can read under [2.0.0](#200). The Steam Frame is a VR headset with an ARM processor, so all of that belongs together.
- **The Steam store version of the manager moved to 1.9.0.** Steam has to accept it first, and nothing else should have to wait for that.
- **Remote Play Together:** Steam doesn't have it for Titanfall 2. We look again for 1.9.0.
- **Other mod managers:** FlightCore can't install PartyUp, because it doesn't install mods with a plugin. r2modman and the Thunderstore Mod Manager leave the plugin out. The PartyUp Manager can install into their profiles.
- **Some Frontier Defense maps are greyed out for now:** War Games, Thaw, Drydock and Rise. Enemies get stuck there.

## 1.8.0 and Manager 0.4.0, planned for January 10, 2027
A tick means it's built and passed the tests on one Windows PC. What's still open needs fixing, real players or real devices. How to get it: [Release channels](README.md#release-channels).

**Split screen**
- [x] **Up to four players on one screen,** in private matches and in Frontier Defense, each with their own loadouts, settings and pause menu. Another controller joins with Start in the private match lobby.
- [ ] **It starts however you open the game.** In 1.8.0-labs.1 it doesn't when you use Play or Steam. Fixed for the next test build.
- [ ] **One list with every controller,** with whose it is, also during a match. In the next test build.
- [x] **Couches and friends online together:** a couch can host, and it can come along to a friend's match.
- [x] **As many players as the PC can take:** PartyUp looks at it once and says so.
- [ ] **On a Steam Machine and a Steam Deck:** four players on the Steam Machine and two on the Steam Deck are the goal.

**Frontier Defense**
- [x] **Play it in private matches with your party.** Northstar doesn't have the finished mode, so PartyUp has its own, written from scratch. It comes with PartyUp, so there's nothing else to install, and it needs no separate server.
- [x] **Every difficulty, and four maps:** Forwardbase Kodai, Black Water Canal, Homestead and Angel City.
- [ ] **War Games, Thaw, Drydock and Rise.** They're in the list, but greyed out until enemies find their way there.

**Controller**
- [x] **Every page works with a controller:** the server and friend lists scroll past the last row, everything in Party Settings can be reached, and hints match the controller.
- [x] **D-pad Right in a match:** tap it for a Party Ping where you're looking, or hold it for the Quick Chat ring, pick a line with the right stick and let go to send. It keeps its normal job wherever the game uses it itself, and Party Settings has a switch for it.
- [x] **Voice chat with a controller:** X while the Quick Chat ring is open mutes your microphone, and the whole Voice Chat page works without a mouse.
- [x] **On-screen keyboard:** Steam's keyboard opens for search, chat and names when you're on a controller.
- [x] **Large Layout in the game:** for touch on the Steam Deck and for playing from the couch, with Auto, On and Off in Party Settings. Touch is for menus, not for playing. On a real Steam Deck, taps often do nothing in 1.8.0-labs.1. Fixed for the next test build.
- [x] **Controller layouts:** the manager shows what goes on which button of a Steam Deck, a Steam Controller and other controllers, and opens Steam's page for it.

**Fixes**
- [x] **Your loadouts in private matches:** they're on you before you spawn, and stay there on every map. The host only gets your loadouts, never your login.
- [x] **Connect with Password:** the password box is visible again.
- [x] **Private matches are for your party only.** In 1.7.0, somebody on the same network as the host could get in.
- [x] **Borderless with a resolution lower than the monitor's** no longer crashes the game at the start.

**The manager, from the install to the update**
- [x] **Easy install and uninstall:** it installs itself, always shows the one next step, and one button fixes problems. Uninstall removes only PartyUp, or puts Titanfall 2 back to normal.
- [x] **One Play button:** it starts Northstar through Steam, with the Steam overlay. A small arrow next to it picks Northstar or the official game.
- [x] **Launch options** for the game, set in the manager.
- [x] **Mod profiles:** make, copy and switch between sets of mods.
- [x] **Move in from another manager:** profiles from r2modman and Thunderstore Mod Manager can be copied over. Nothing is deleted from the other app.
- [x] **Mods from a file,** GitHub or GitLab, for mods that aren't on Thunderstore.
- [x] **Other Northstar versions:** go back to an older one, or try a release candidate.
- [x] **Install with Mod Manager** on Thunderstore's website opens the manager. It asks before taking over that button, because r2modman uses it for other games too.
- [x] **Touch, mouse and keyboard, or a controller in the manager,** on Linux and Windows.

Tools for dedicated servers and other games aren't planned.

**Linux and SteamOS**
- [x] **PartyUp Manager for Linux:** one AppImage that finds Steam and the game, installs GE-Proton, Northstar and PartyUp, starts the game through Steam and updates itself. One command in Desktop Mode sets it all up and puts it in your Steam library. After that you play from Game Mode.
- [ ] **The manager's window on a Steam Deck:** in 0.4.0-testing.1 it's too big in Game Mode and doesn't open in Desktop Mode. Fixed for the next test build.
- [ ] **PartyUp on Linux:** the game runs through Proton, so the mod stays the same, and friends on Windows and on Linux play in one party. In 1.8.0-labs.1, parties don't show up on Linux. Fixed for the next test build, and it still has to be tried on a real one. Problems with the EA app on Linux are outside PartyUp's control.

**Testers wanted**
- [ ] **On a Linux PC, a Steam Deck, a Steam Machine or a Windows handheld:** connecting to Steam, invites, private matches, voice chat and split screen.
- [ ] **Four players on one screen,** with four real controllers.
- [ ] **With friends in other homes:** private matches with everybody's own loadouts, split screen on both sides, Frontier Defense from the first wave to the last, and Windows and Linux in one party.
- [ ] **Full parties:** leaving and rejoining in the middle of a match, handing over the leader while hosting, servers with mods, and Ask to Join from Discord.
- [ ] **PartyUp with [Ion](https://github.com/r2ion/Ion):** find out if they work together. Ion plays on the official servers and PartyUp brings the Steam party, but both change the lobby menu.

You tried one of these? [Tell us how it went](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/issues), also if everything worked.

## 1.9.0
Playing together against the AI: the campaign, and private matches.
- [ ] **Campaign co-op:** play the campaign with your party, online or in split screen: start a mission together and stay together from level to level. It learns from [cat_or_not](https://github.com/catornot)'s co-op work for Northstar and from [CoopLab](https://github.com/Lutzemon/cooplab).
- [ ] **AI enemies in private matches:** you and your party against AI Titans, grunts and Pilots, for friends who aren't ready for real opponents. First Attrition, Titan Brawl and Last Titan Standing, then Pilots vs. Pilots and Skirmish, then Amped Hardpoint and Bounty Hunt. It only works on maps where the AI knows its way around.
- [ ] **AI difficulty levels:** from easy for new players to hard. They change how well the AI aims, how fast it reacts and what it uses.
- [ ] **Smarter AI Pilots:** at first they run and shoot. After that, the goal is wallrunning, double jumps, sliding, grenades, and abilities like Grapple, Cloak and Stim. It's the hardest part, so they may never move as well as a real player.
- [ ] **The manager in the Steam store,** for Windows and Linux. Steam has to accept it first. You can still download it here instead.
- [ ] **Remote Play Together,** if Steam allows it: split screen with a friend over the internet. Steam doesn't have it for Titanfall 2 today.

## 2.0.0
VR support is planned, but on hold: [CircuitLord](https://github.com/CircuitLord/CircuitLordVRModInstaller)'s next version of Titanfall 2 VR is coming soon and changes a lot, so PartyUp waits for it.
- [ ] **VR support:** parties, invites and the Party page in a headset.
- [ ] **VR multiplayer** with your party.
- [ ] **VR co-op:** the campaign in VR with your party, after campaign co-op in 1.9.0.
- [ ] **Devices with an ARM processor,** like the Steam Frame: the manager needs its own version for them.

## Also planned
Smaller additions that can arrive in any version.
- [ ] **An official copy check:** the manager and PartyUp say if you have the real PartyUp or a changed one. It works without a server and never locks anybody out.
- [ ] **Translations:** every text is in a file of its own since 1.8.0, for the mod and the manager. It's English only for the moment.
- [ ] **The manager on [Flathub](https://flathub.org),** the app store on the Steam Deck (Discover, in Desktop Mode) and on many Linux distros. They have to accept it first.

## PartyUp Manager
The app that installs and updates PartyUp. It has its own releases (`manager-<version>`), separate from the mod. What's in testing for it is under 1.8.0 above.
- [x] **Network tab for the Steam relay:** checks Steam and its relay network instead of UPnP and port forwarding, and cleans up the old UDP 37015 firewall rule *(manager 0.2.0)*
- [x] **Checklist Home:** Steam, EA App, Titanfall 2, Northstar, PartyUp and the manager, each OK, Missing or Update; **Install Everything / Update Everything** in one click; **Play** starts Steam and the EA app, then the game. Steam and the EA app are started, never installed *(manager 0.2.0)*
- [x] **Northstar setup:** install and update Northstar itself, so FlightCore isn't needed *(manager 0.2.0)*
- [x] **Mods tab:** the installed mods in your game folder and in each r2modman or Thunderstore Mod Manager profile, with version and on/off; profiles can install PartyUp and launch. Replaces the Thunderstore and FlightCore sections *(manager 0.2.0)*
- [x] **All Versions** on Versions, to install any PartyUp release, older ones included; going back to the stable manager from testing *(manager 0.2.0)*
- [x] **Tools → Folders:** choose the Titanfall 2 folder, and point to `steam.exe` or `EADesktop.exe` if they aren't found *(manager 0.2.0)*
- [x] **Self-update cleanup:** removes older copies of the manager from its folder on every start *(manager 0.2.0)*
- [x] Title Case across the manager's menus *(manager 0.2.0)*
- [x] **Check for Updates** on Home, and test builds no longer show as OK *(manager 0.2.1)*
- [x] **Join from the manager with PartyUp:** Join works while the game is open, the party follows, and the manager shows where you are *(manager 0.3.0, with PartyUp 1.7.0)*. Servers that need mods don't restart the game.
- [x] **Player counts:** how many pilots are on how many servers, and which of your Steam friends are playing, on Home. *(manager 0.3.0)*
- [x] **Servers tab:** populated Northstar servers with players, map, mode and the mods each one needs. Join gets what you're missing from Thunderstore first. *(manager 0.3.0)*
- [x] **Mods from Thunderstore:** search, install, update, switch on or off and remove. *(manager 0.3.0)*
- [x] **Says which mod broke the game:** if the menus or a match don't load, Home names the mod and offers the way back. *(manager 0.3.0)*

## Released in 1.7.0
Dec 24, 2026. What was planned as 1.7 to 2.0. The details are in the [changelog](package/CHANGELOG.md).

**Servers and menus**
- [x] **Server picker for the party:** the leader browses servers in a PartyUp list that shows free slots, and can pick only servers with room for the whole party.
- [x] **Party-size filter:** hide servers without room for your whole party *(part of the server picker)*.
- [x] **"Wait for me" queue:** if the leader's server is full, members wait in a queue and join as slots open.
- [x] **Party matchmaking:** "find a server for 4", which picks a populated server with room for everyone.
- [x] **Keybinds screen:** a PartyUp section on the game's own Key Bindings page.
- [x] **Relay ping** shown on the Party page.
- [x] **Lobby chat panel like the original:** restyle the party chat panel at the bottom of the lobby to match Titanfall 2's own Network panel: a "PARTY | name" header, members in rows across the panel with a status icon, and the same fonts and spacing.
- [x] **Sync and Join:** gets the mods the leader's server needs and joins without a restart, and the party sees who's missing what.
- [x] **Servers with long names** can be followed and joined.
- [x] **Borderless** in the game's Video settings and **Audio Output** in its Audio settings.
- [x] **Readable settings pages:** the game's Video, Audio, Controls, Server Browser and Mods pages over the snowy lobby.
- [x] **Scoreboard after a match:** it no longer closes the menus after Free for All, Gun Game or Sticks and Stones, and shows both teams after the others.

**Private matches**
- [x] **Party chat, the Party page and invites** in the private match lobby, and party chat on its map, mode and settings screens.
- [x] **Switch Teams** says why when the mode has no teams to switch.
- [x] **Loadout changes made in a private match are kept,** and loadouts no longer revert on public servers.
- [x] **Following the leader to a public server** when their private match hosting was left on ("the Steam relay didn't open").
- [x] **Private matches keep their own name,** so members always reach the leader's match, and only the leader can press Start Match.
- [x] **Capture the Flag on maps without flags:** the match no longer ends at the first kill.

**In a match**
- [x] **Party HUD:** small in-match list of party members: who's alive, and their titan's status.
- [x] **AFK detection:** marks idle members so the party doesn't drag them into a match.
- [x] **Party scoreboard highlight:** party members are highlighted on the scoreboard.
- [x] **Party markers:** a marker over party members on your team.
- [x] **Party pings and callouts:** party-only map pings or quick callouts ("Titan ready", "Need help").
- [x] **Quick chat wheel:** party-only quick messages in a ring, with number keys.
- [x] **Titanfall callout:** a quick callout, shown only to the party, of where your titan is dropping.

**Voice chat**
- [x] **Party voice chat:** voice chat that works across servers, through Steam networking.
- [x] **Voice Chat page:** choose the microphone and output, gain, volume, activation threshold with a live level, and Push to Talk, Always On, Muted or Off.

**Steam, Discord and Spotify**
- [x] **Steam's own invite window:** Invite Friends in the menus opens Steam's friend picker over the game.
- [x] **Steam rich presence:** friends see your party size and match in Steam, and can join.
- [x] **Discord Rich Presence and invites:** shows your party as PartyUp Northstar, and friends can join from Discord.
- [x] **Spotify integration:** show the party what you're listening to, and share a Jam from the Party page.
- [x] **PartyUp's Discord status instead of Northstar's**, with the score, and Ask to Join answered on the Party page.

## Earlier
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
- [x] Quick chat messages: `/p q <1-8>` (1.2.0 beta; the wheel came in 1.7.0)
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
