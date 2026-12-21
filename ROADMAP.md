# PartyUp Roadmap

Ideas and planned work for PartyUp. Nothing here is promised: it's a one-person project, and things move as time allows. Have an idea or want something prioritized? [Open an issue](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/issues).

Items marked *server add-on* need code running on the server as well. PartyUp itself stays client-side.

## Now: 1.5 (private matches through the Steam relay)
The party leader presses **Host Private Match** and the party is pulled in, with no port forwarding and no passwords. Being playtested in Labs; see [docs/1.5-labs-playtest.md](docs/1.5-labs-playtest.md).
- [x] **Host through the Steam relay:** no port forwarding, no router settings, IPs hidden, party members only *(1.5.0-labs.2, tentatively working: first successful two-player test)*
- [x] **No passwords:** only party members get through the relay, so private matches need none *(1.5.0-labs.2)*
- [x] **Relay diagnostics:** packet counts in Diagnostics and in the "didn't answer" message *(1.5.0-labs.1)*
- [ ] **Keep your loadouts** in relay matches *(1.5.0-labs.3, needs testing)*
- [ ] **Rejoin Match** on the Party page and `/p back`: members rejoin the leader; the leader rejoins the last match and the party follows *(1.5.0-labs.3, needs testing)*
- [ ] **Ready up gates the leader:** Server Browser and Private Match stay greyed out until everyone is ready *(1.5.0-labs.3, needs testing)*
- [ ] **More testers:** different networks and households, 3+ player parties, full matches start to finish
- [ ] **Leave and rejoin** a relay match mid-game, and leader hand-over while hosting
- [ ] **Relay ping** shown on the Party page
- [ ] **Promote to alpha** once several sessions go cleanly, then beta and stable

## Next up
- [ ] **Team sync:** put party members on the same team where possible *(server add-on)*.

## Party basics
- [ ] **Party HUD:** small in-match list of party members: who's alive, and their titan's status.
- [ ] **AFK detection:** marks idle members so the party doesn't drag them into a match.

## Following and servers
- [ ] **"Wait for me" queue:** if the leader's server is full, members wait in a queue and join as slots open.
- [ ] **Server picker for the party:** the leader browses servers in a PartyUp list that shows free slots, and can pick only servers with room for the whole party.
- [ ] **Party-size filter in the server browser:** hide servers without room for your whole party. *(On hold: needs changes to Northstar's server browser; planned as part of the PartyUp server picker instead.)*
- [ ] **Party matchmaking:** "find a server for 4", which picks a populated server with room for everyone.
- [ ] **Party playlist:** the leader queues modes and maps ("3 rounds Attrition, then LTS"), and the party follows the queue.

## Playing together
- [ ] **Party scoreboard highlight:** party members are highlighted on the scoreboard. *(On hold: needs changes to Northstar's scoreboard that clash with HUD mods.)*
- [ ] **Party markers:** party members get a distinct outline or color in-match *(may need a server add-on)*.
- [ ] **Party pings and callouts:** party-only map pings or quick callouts ("Titan ready", "Need help").
- [ ] **Quick chat wheel:** radial menu of party-only quick messages and emotes.
- [ ] **Titanfall callout:** a quick callout, shown only to the party, of where your titan is dropping.
- [ ] **Squad spawn:** spawn near party members *(server add-on)*.
- [ ] **Reserved slots:** the server holds a slot for incoming party members for a few seconds *(server add-on)*.
- [ ] **Spectate a party member:** watch a party member's match while you wait for a slot *(server add-on)*.
- [ ] **Party voice chat:** voice chat that works across servers, through Steam networking.

## Social
- [ ] **Steam rich presence:** friends see "In a PartyUp party (3/8) on <server>" in Steam, with a join button.
- [ ] **Party stats:** end-of-match summary of the party's kills, deaths, and best player.

## Discord
- [ ] **Discord Rich Presence:** shows party size and server in Discord, with an "Ask to join" button.

## Comfort and accessibility
- [ ] **Keybinds:** keys for party chat, ready up, and opening the party screen. *(For now: bind `party` commands in the console; see `/p keys`. A settings screen is still planned.)*
- [ ] **Full controller support** in the invite and party screens. *(On hold: needs testing with a controller.)*
- [ ] **Translations:** party screens in other languages.

## Privacy and control
- [ ] **OBS party overlay:** a local web page showing party members and status, for stream overlays.

## Community servers
- [ ] **Party-friendly server badge:** servers running the PartyUp server add-on get a badge, plus team sync and reserved slots *(server add-on)*.

## Steam and install
- [ ] **PartyUp Lite for FlightCore:** a version with no plugin (no `.dll`) that FlightCore can install directly.
- [ ] **Steam's own invite window:** Steam's *"Choose Friend to Invite"* window as well as PartyUp's in-game list.
- [ ] **Steam overlay (Shift+Tab):** make the overlay work when the game is launched through Northstar.

## Done
- [x] **Party page:** Networks > Inbox became a full Party page with actions, settings and member options *(1.4.0 alpha)*
- [x] **Better server identification:** follow the leader to the exact server they're on, not by server name, so servers with the same name can't send the party to the wrong place. *(1.3.0 beta; falls back to the name when it can't tell servers apart)*
- [x] **Auto-rejoin:** if you disconnect or crash, PartyUp puts you back on the leader's server when you restart. *(1.3.0 beta; within 15 minutes)*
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
