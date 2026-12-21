# Changelog

## 1.0.3
- Fixed the menus not taking clicks after Steam connected. Steam now runs in a small helper program (`bin/PartyUpSteam.exe`) that the plugin starts and talks to, so Steam never hooks the game itself.
- The party leader no longer publishes their own lobby as a server to follow; members only follow once the leader joins a real server.

## 1.0.2
- Fixed the menus freezing after Steam connected: the Steam overlay is no longer drawn in the game. Invite friends from the Steam friends list (right-click, Invite to Game).
- The mod no longer breaks the menus if the plugin fails to load; the Party screen explains the problem instead.

## 1.0.1
- Fixed a UI script compile error that stopped the Party button and Networks menu buttons from loading.
- Fixed a menu crash ("Execution reached script marked as unreachable") from the main menu Party footer button.

## 1.0.0
- First release: Steam party invites, follow the party leader, /p party chat, Networks menu Party screen.
