# Changelog

## 1.1.1 (beta)
Follow-the-leader fixes:
- Leaving the leader's server yourself no longer pulls you straight back in. You follow again when the leader moves, or type `/p follow`.
- When the leader leaves the party, the new leader is announced and members wait for them to join a new server instead of being dragged along or chasing the old leader's server.
- The leader only shares a server once they're fully in it, so loading screens no longer send members back and forth.
- Failed joins (full server, missing mods, password) stop after 3 tries with the reason, instead of retrying forever. `/p follow` tries again.
- If the game crashes, you now leave the Steam party right away instead of staying in it as a ghost.

Installer:
- PartyUp-Setup now shows the installed version, lets you change the Titanfall 2 folder any time (and remembers it), and can check GitHub for updates and betas.

## 1.1.0
- New **Invite Friends** screen: your Steam friends list in the game, with a search box. Click a friend to send a Steam invite; a party is created for you if needed.
- The lobby's NETWORK chat box is now party chat, and its header shows the party and who's in it.
- Party messages show in the lobby chat box as well as in match chat.
- The Party screen has **Create Party** and **Invite Friends** buttons.
- Fixed "Connecting to Steam..." being reported as an error at startup.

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
