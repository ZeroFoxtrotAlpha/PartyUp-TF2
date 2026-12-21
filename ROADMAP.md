# PartyUp Roadmap

Ideas and planned work for PartyUp. Nothing here is promised: it's a one-person project, and things move as time allows. Have an idea or want something prioritized? [Open an issue](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/issues).

Items marked *server add-on* need code running on the server as well. PartyUp itself stays client-side.

## Next up
- [ ] **Better server identification:** follow the leader to the exact server they're on, not by server name, so servers with the same name can't send the party to the wrong place.
- [ ] **Better private matches with Steam lobbies:** set up private matches through your Steam party instead of passwords and server names. The leader picks the mode and map, and the party joins together.
- [ ] **Team sync:** put party members on the same team where possible *(server add-on)*.

## Party basics
- [ ] **Party HUD:** small in-match list of party members: who's alive, and their titan's status.
- [ ] **Join notifications:** a pop-up and sound when someone joins or leaves the party, or the leader switches servers.
- [ ] **Ready check:** the leader asks "ready?", and members answer with one key before the party jumps to a new server.
- [ ] **Transfer leader:** `/p lead <name>` hands leadership to someone else on purpose.
- [ ] **Kick member:** the leader can remove someone from the party.
- [ ] **Party name and tag:** name your party; the tag shows in party chat and the HUD.
- [ ] **Private / open parties:** open parties let friends of members join without an invite.
- [ ] **Party password:** optional code to join a party from a link.
- [ ] **AFK detection:** marks idle members so the party doesn't drag them into a match.

## Following and servers
- [ ] **Auto-rejoin:** if you disconnect or crash, PartyUp puts you back on the leader's server when you restart.
- [ ] **Follow delay setting:** choose the mid-match warning time (0 to 30 seconds), or "join after this match ends".
- [ ] **"Wait for me" queue:** if the leader's server is full, members wait in a queue and join as slots open.
- [ ] **Mod check before following:** warns which mods a member is missing for the leader's server, with a link to get them.
- [ ] **Party mod list:** the leader shares a recommended mod list, and members see what to install.
- [ ] **Server picker for the party:** the leader browses servers in a PartyUp list that shows free slots, and can pick only servers with room for the whole party.
- [ ] **Party-size filter in the server browser:** hide servers without room for your whole party.
- [ ] **Party matchmaking:** "find a server for 4", which picks a populated server with room for everyone.
- [ ] **Vote on next server:** members vote between 2 or 3 servers the leader suggests.
- [ ] **Party playlist:** the leader queues modes and maps ("3 rounds Attrition, then LTS"), and the party follows the queue.

## Playing together
- [ ] **Party scoreboard highlight:** party members are highlighted on the scoreboard.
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
- [ ] **Invite links:** copy a `steam://` link that joins your party, to paste in Discord.
- [ ] **Recent players:** a list of people you played with recently, with a quick invite.
- [ ] **Saved groups:** save a friend group ("Friday squad") and invite them all at once.
- [ ] **Clan / group mode:** persistent groups bigger than 8, with roles and a shared roster.
- [ ] **Party loadout sharing:** send your loadout to the party; others can copy it with one click.
- [ ] **Party stats:** end-of-match summary of the party's kills, deaths, and best player.
- [ ] **Lobby music:** the leader picks lobby music that plays for the whole party.
- [ ] **Scheduled sessions:** the leader sets "playing at 9 PM", and members get a Steam or Discord reminder.

## Discord
- [ ] **Discord Rich Presence:** shows party size and server in Discord, with an "Ask to join" button.
- [ ] **Discord webhook:** posts "Party is on <server>, come join" to a Discord channel.

## Comfort and accessibility
- [ ] **Keybinds:** keys for party chat, the ready check, and opening the party screen.
- [ ] **Full controller support** in the invite and party screens.
- [ ] **Sound cues:** distinct sounds for party chat, invites, and following.
- [ ] **Colorblind-friendly party colors** for chat and markers.
- [ ] **Compact mode:** option to hide the party HUD and notifications while playing.
- [ ] **Translations:** party screens in other languages.

## Privacy and control
- [ ] **Do Not Disturb:** block party invites, or only accept them from favorites.
- [ ] **Block list:** never receive party invites from certain people.
- [ ] **Mute in party chat:** mute a member's party messages just for you.
- [ ] **Streamer mode:** hides friends' names and server names on screen.
- [ ] **OBS party overlay:** a local web page showing party members and status, for stream overlays.

## Community servers
- [ ] **Party-friendly server badge:** servers running the PartyUp server add-on get a badge, plus team sync and reserved slots *(server add-on)*.

## Reliability and support
- [ ] **Diagnostics button:** one click copies a report (versions, Steam status, recent errors) for bug reports.
- [ ] **Version mismatch warning:** warns when party members run different PartyUp versions.
- [ ] **In-game update notice:** the party screen says when a newer PartyUp is out, and links to the download. It doesn't install anything.

## Steam and install
- [ ] **PartyUp Lite for FlightCore:** a version with no plugin (no `.dll`) that FlightCore can install directly.
- [ ] **Steam's own invite window:** Steam's *"Choose Friend to Invite"* window as well as PartyUp's in-game list.
- [ ] **Steam overlay (Shift+Tab):** make the overlay work when the game is launched through Northstar.

## Done
- [x] Follow-the-leader fixes: no pull-back after leaving, clean leader changes, retry limit and crash cleanup (1.1.1 beta)
- [x] Setup that shows the installed version, can change the folder and updates from GitHub (1.1.1 beta)
- [x] In-game Invite Friends with search, and lobby party chat (1.1.0)
- [x] Steam parties, follow the leader, `/p` party chat, password sharing (1.0)
