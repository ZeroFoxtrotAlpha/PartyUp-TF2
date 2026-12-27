# Settings the game and the manager share

PartyUp in the game and the PartyUp Manager both have settings. Two of them are the same setting:

| Setting | Why it's shared |
| --- | --- |
| **Large Layout** (Auto, On, Off) | Both have large pages, and which one you want depends on the screen in front of you, not on the program. |
| **Streamer Mode** | It hides your friends' names. The manager shows them too, on Home and in your party. |

Change one, and the other follows within a few seconds. They meet in a small file: `%APPDATA%\PartyUp\shared.json` on Windows, and the same place inside the game's Proton folder on Linux. If the file is missing or damaged, each side keeps what it has.

## Why the others stay apart

- **What PartyUp does in a match or a menu:** following the leader, the party HUD, markers, D-pad Right, chat colors, party sounds and voice chat. They're explained where you see what they do, and nothing in the manager depends on them.
- **Do Not Disturb, Private Party and Discord Status:** they only count while the game is running.
- **What the manager knows about this PC:** folders, launch options, the size of its window, and what Play starts.
- **Stable or testing versions:** only the manager installs updates, so only the manager asks.

To share another one, add its name to `NAMES` in `plugin/src/shared.rs`, to `PartyUp_SharedInit` in `ui/partyup_shared.nut` and to `follow_game` in `installer/src/app/mod.rs`. All three have to know it.