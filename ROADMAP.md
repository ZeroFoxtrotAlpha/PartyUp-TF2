# PartyUp Roadmap

Ideas and planned work for PartyUp. Nothing here is promised: it's a one-person project, and things move as time allows. Have an idea or want something prioritized? [Open an issue](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/issues).

Everything here is client-side: PartyUp never needs anything on the server.

**1.7.0 is the current version.** Controller support and fixes come next in 1.7.1. Frontier Defense is its own project after that. Manager 0.4.0 and PartyUp 1.8.0 bring VR, Steam features and one launcher for everything, and 1.9.0 brings Linux. None of them has a date yet.

## 1.7.1
PartyUp with a controller, and fixes for 1.7.0.

**Controller**
- [ ] **Every page works with a controller:** the server and friend lists scroll past the last row, everything in Party Settings can be reached, and hints match the controller.
- [ ] **D-pad Right in a match:** tap it for a Party Ping where you're looking, or hold it for the Quick Chat ring, pick a line with the right stick and let go to send. Center the stick or press B to cancel. It keeps its normal job on the scoreboard, on the respawn screen and in Frontier Defense, and Party Settings has a switch for it. Controller layouts stay as they are.
- [ ] **Voice chat with a controller:** press X (Square on PlayStation) while the Quick Chat ring is open to mute or unmute your microphone, and set up the whole Voice Chat page without a mouse. Always On needs no button, so PartyUp suggests it when you play with a controller.

**Fixes**
- [ ] **Loadouts on every map:** in private matches they sometimes don't come through, because PartyUp can stop sending them when the match starts. Send them again on every map, and keep them when you download mods on the way in.
- [ ] **Loadouts before you join:** send them to the host through the Steam party instead of the match, so they're on you before you spawn and stay there on the next map. The host only gets your loadouts, never your login. If the host has an older PartyUp, they're sent the way they are now.
- [ ] **Connect with Password:** make the password box visible again. The darker menus in 1.7.0 hide it. Check the other darker pages for the same problem.
- [ ] **Frontier Defense message:** say why the mode can't be picked in private matches yet. Nothing tells you that today.

## Frontier Defense
Its own project, after 1.7.1. It comes when it's ready, not with a certain version.
- [ ] **Play it in private matches with your party.** Northstar doesn't have the finished mode, so PartyUp gets its own, written from scratch. It comes with PartyUp, so there's nothing else to install, and it needs no separate server.
- [ ] **First version:** Forwardbase Kodai on Easy and Regular, for four players like the original.
- [ ] **After that:** Hard, Master and Insane, then more maps.

## 1.8.0 and Manager 0.4.0
One launcher for PartyUp, Northstar, mods and VR. VR comes first, then starting the game through Steam.

**VR**
- [ ] **Titanfall 2 VR in the manager:** install, update and remove [Titanfall 2 VR](https://github.com/CircuitLord/CircuitLordVRModInstaller), CircuitLord's VR mod, and its bHaptics add-on, without a second launcher. If you already have it, the manager uses what's there. The mod is his and closed source, so the manager downloads it from his own page and never ships its own copy.
- [ ] **One Play button:** a small arrow next to Play picks Northstar, VR or the official game. Play remembers your choice and shows it on the button, so it stays one click. VR is only listed if you have the VR mod, and its updates go in before the game starts.
- [ ] **Everything else for VR:** the VR mod's beta version, what's new, your VR campaign saves and crash reports. The VR mod stays on the Northstar version it was made for.
- [ ] **PartyUp in the VR mod:** installed and updated there too, once it's tested in VR.
- [ ] **Play in VR from the game's main menu:** asks first, then closes the game and starts it again in VR. This one is part of PartyUp 1.8.0.

The VR mod only has the campaign for now. Parties in VR are under Planned, not scheduled.

**Steam**
- [ ] **Play through Steam:** the manager's Play button starts Northstar through Steam. It's still one button. If Steam asks a question before every start, the manager notices and offers a toggle in Tools that stops it. The rest of this list needs this.
- [ ] **Steam overlay (Shift+Tab)** from the manager's Play button. It already works in 1.7.0 if you start the game in Steam with the launch option `-northstar`.
- [ ] **On-screen keyboard:** Steam's keyboard opens for search, chat and names when you're on a controller.
- [ ] **Controller layouts:** ready-made Steam layouts for the Steam Deck, the Steam Controller and regular controllers, with push to talk, mute and Party Ping on back buttons, Quick Chat on a trackpad, and gyro aiming. Named PartyUp actions in Steam's own controller settings aren't planned, because the game's publisher would have to turn them on.

**So you don't need another mod manager**
- [ ] **Official game:** start Titanfall 2 for the official servers, from the arrow next to Play.
- [ ] **Launch options** for the game, set in the manager.
- [ ] **Mod profiles:** make, copy and switch between sets of mods in the manager. It only uses the profiles of r2modman and Thunderstore Mod Manager today.
- [ ] **Move in from another manager:** mods in your game folder already show up, and profiles from r2modman and Thunderstore Mod Manager can be copied over. Nothing is deleted from the other app.
- [ ] **Mods from a file** on your PC.
- [ ] **Other Northstar versions:** go back to an older one, or try a release candidate.
- [ ] **Install with Mod Manager** on Thunderstore's website opens the manager. It asks before taking over that button, because r2modman uses it for other games too.

Tools for dedicated servers and other games aren't planned.

## 1.9.0 and Manager 0.5.0
Linux, tested on the Steam Deck and Steam Machine first and open to any distro.
- [ ] **PartyUp on Linux:** the game runs through Proton, so the mod stays the same. Parties, invites, private matches, Sync and Join and voice chat get tested there, and fixed where needed. Discord status may need an extra tool, and problems with the EA app on Linux are outside PartyUp's control.
- [ ] **PartyUp Manager for Linux:** one AppImage that finds Steam and the game, installs Northstar and PartyUp, starts the game through Steam and updates itself. Set it up in Desktop Mode, then add it to your Steam library to use it in Game Mode.
- [ ] **Touch, mouse and keyboard, or a controller in the manager,** on Linux and Windows. You can switch at any time. With a controller, the D-pad moves, A presses, B goes back and the bumpers change pages. Touch gets larger buttons.
- [ ] **Large Layout in the game:** for touch on the Steam Deck and for playing from the couch, with Auto, On and Off in Party Settings. Rows are about twice as tall, lists get large Up and Down buttons, and you can tap a whole slice of the Quick Chat ring. It covers party members, Ready Up, invites, the server list, text boxes and voice chat: your microphone, the volume, and muting someone. Touch is for menus, not for playing.
- [ ] **Steam Frame:** the normal game on a flat screen in the headset, and Titanfall 2 VR from the manager. The headset has a different kind of processor, so the manager needs its own version for it.

## Testing
The Steam Deck test decides how much work 1.9.0 is.
- [x] **1.7.0 started through Steam, on Windows:** the Steam overlay opens, and the menus still work after it closes. *(Dec 25, 2026)*
- [ ] **1.7.0 on a Steam Deck:** connecting to Steam, invites, private matches and voice chat.
- [ ] **Full parties:** leaving and rejoining in the middle of a match, handing over the leader while hosting, servers with mods, Ask to Join from Discord, and Capture the Flag on a custom map.
- [ ] **PartyUp with [Ion](https://github.com/r2ion/Ion):** find out if they work together. Ion plays on the official servers and PartyUp brings the Steam party, but both change the lobby menu. The party couldn't follow the leader through official matchmaking.
- [ ] **PartyUp in VR:** find out if it loads in the VR mod, and if the Party page can be read and used in a headset.

## Planned, not scheduled
These depend on other people's projects or approval, so none of them has a date.
- [ ] **Parties in VR:** parties, invites, following the leader and party chat in [Titanfall 2 VR](https://github.com/CircuitLord/CircuitLordVRModInstaller), CircuitLord's VR port of Titanfall 2 built on Northstar, with the Party page and Invite Friends usable in a headset, the Steam Frame included. For when its multiplayer is back: the open beta ended in November 2026.
- [ ] **Campaign co-op:** play the campaign with your party: invite, start a mission together and stay together from level to level. PartyUp would bring the party, and the co-op itself would come from [cat_or_not](https://github.com/catornot)'s co-op work for Northstar or from [CoopLab](https://github.com/Lutzemon/cooplab), whichever is ready and fits.
- [ ] **AI enemies in private matches:** you and your party against AI Titans, grunts and Pilots, for friends who aren't ready for real opponents. It comes together with campaign co-op or after it. First Attrition, Titan Brawl and Last Titan Standing, then Pilots vs. Pilots, Skirmish, Amped Hardpoint and Bounty Hunt. It only works on maps where the AI knows its way around.
- [ ] **AI difficulty levels:** from easy for new players to hard. They change how well the AI aims, how fast it reacts and what it uses.
- [ ] **Smarter AI Pilots:** at first they run and shoot. After that, the goal is wallrunning, double jumps, sliding, grenades, and abilities like Grapple, Cloak and Stim. It's the hardest part, so they may never move as well as a real player.
- [ ] **VR campaign co-op:** play the campaign in VR with your party. It needs the VR mod and the co-op work to run together, so it comes after both of them.
- [ ] **The manager in app stores:** after the manager for Linux in 1.9.0. First [Flathub](https://flathub.org), which is the app store on the Steam Deck (Discover, in Desktop Mode) and on many Linux distros. Then the Steam store, for Windows and Linux. Both have to accept it first. It stays free, and you can always download it here instead.

## Also planned
Smaller additions that can arrive in any version.
- [ ] **Translations:** move the menu text into a string file, then add languages, for the mod and the manager.
- [ ] **Mods from GitHub and GitLab** in the manager, for mods that aren't on Thunderstore.

## PartyUp Manager
The Windows app that installs and updates PartyUp. It has its own releases (`manager-<version>`), separate from the mod. What's next for it is in 1.8.0 and 1.9.0 above.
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
