# PartyUp Roadmap

Ideas and planned work for PartyUp. Nothing here is promised: it's a one-person project, and things move as time allows. Have an idea or want something prioritized? [Open an issue](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/issues).

Items marked *server add-on* need code running on the server as well. PartyUp itself stays client-side.

## Next up
- [ ] **Better private matches with Steam lobbies:** set up private matches through your Steam party instead of passwords and server names. The leader picks the mode and map, and the party joins together.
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
- [ ] **Clan / group mode:** persistent groups bigger than 8, with roles and a shared roster.
- [ ] **Party loadout sharing:** send your loadout to the party; others can copy it with one click. *(On hold: writing loadouts safely needs in-game testing.)*
- [ ] **Party stats:** end-of-match summary of the party's kills, deaths, and best player.

## Discord
- [ ] **Discord Rich Presence:** shows party size and server in Discord, with an "Ask to join" button.

## Comfort and accessibility
- [ ] **Keybinds:** keys for party chat, the ready check, and opening the party screen. *(For now: bind `party` commands in the console; see `/p keys`. A settings screen is still planned.)*
- [ ] **Full controller support** in the invite and party screens. *(On hold: needs testing with a controller.)*
- [ ] **Translations:** party screens in other languages.

## Privacy and control
- [ ] **OBS party overlay:** a local web page showing party members and status, for stream overlays.

## Community servers
- [ ] **Party-friendly server badge:** servers running the PartyUp server add-on get a badge, plus team sync and reserved slots *(server add-on)*.

## Reliability and support

## Steam and install
- [ ] **PartyUp Lite for FlightCore:** a version with no plugin (no `.dll`) that FlightCore can install directly.
- [ ] **Steam's own invite window:** Steam's *"Choose Friend to Invite"* window as well as PartyUp's in-game list.
- [ ] **Steam overlay (Shift+Tab):** make the overlay work when the game is launched through Northstar.

## Next milestone: 1.5 (private matches)
- [ ] **Private matches without port forwarding:** UPnP self-check with Steam relay fallback. In Labs playtest, see [docs/1.5-labs-playtest.md](docs/1.5-labs-playtest.md).

## PartyUp Manager
The Windows app that installs and updates PartyUp. It has its own releases (`manager-<version>`), separate from the mod.
- [x] **Network tab for the Steam relay:** checks Steam and its relay network instead of UPnP and port forwarding, and cleans up the old UDP 37015 firewall rule; **Launch Game** on Home *(manager 0.2.0, testing)*
- [x] **Mod managers tab** *(manager 0.2.0, testing)*:
  - **Thunderstore:** shows the newest approved PartyUp there and installs or updates from it, as well as from GitHub.
  - **r2modman / Thunderstore Mod Manager:** lists your Northstar profiles, installs, updates and repairs PartyUp in a profile, and launches a profile.
  - **FlightCore:** finds FlightCore and the game folder it uses, and opens it.
- [ ] **Northstar setup:** install and update Northstar itself from the manager, so FlightCore isn't needed at all. PartyUp users would get Northstar and PartyUp from one app.

## Done
- [x] **Party page:** Networks > Inbox became a full Party page with actions, settings and member options *(1.4.0 alpha)*
- [x] **Better server identification:** follow the leader to the exact server they're on, not by server name, so servers with the same name can't send the party to the wrong place. *(1.3.0 beta; falls back to the name when it can't tell servers apart)*
- [x] **Auto-rejoin:** if you disconnect or crash, PartyUp puts you back on the leader's server when you restart. *(1.3.0 beta; within 15 minutes)*
- [x] **Mod check before following:** warns which mods a member is missing for the leader's server, with a link to get them. *(1.3.0 beta; lists the missing mods, doesn't install them)*
- [x] **Recent players:** a list of people you played with recently, with a quick invite. *(1.3.0 beta; Steam friends you've partied with, marked in Invite Friends)*
- [x] **Saved groups:** save a friend group ("Friday squad") and invite them all at once. *(1.3.0 beta)*
- [x] **Join notifications:** a pop-up and sound when someone joins or leaves the party, or the leader switches servers. *(1.2.0 beta)*
- [x] **Ready check:** the leader asks "ready?", and members answer with one key before the party jumps to a new server. *(1.2.0 beta)*
- [x] **Transfer leader:** `/p lead <name>` hands leadership to someone else on purpose. *(1.2.0 beta)*
- [x] **Kick member:** the leader can remove someone from the party. *(1.2.0 beta)*
- [x] **Party name and tag:** name your party; the tag shows in party chat and the HUD. *(1.2.0 beta)*
- [x] **Private / open parties:** open parties let friends of members join without an invite. *(1.2.0 beta)*
- [x] **Follow delay setting:** choose the mid-match warning time (0 to 30 seconds), or "join after this match ends". *(1.2.0 beta)*
- [x] Quick chat messages: `/p q <1-8>` (1.2.0 beta; the radial wheel is still planned)
- [x] **Discord webhook:** posts "Party is on <server>, come join" to a Discord channel. *(1.2.0 beta)*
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
- [x] Steam parties, follow the leader, `/p` party chat, password sharing (1.0)
