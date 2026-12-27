# What works where

PartyUp 1.8.0 and PartyUp Manager 0.4.0, which are in testing.

- **Yes**: works, and was tested on that system.
- **Not tested yet**: it's in there and works in our tests, but nobody has tried it on the real thing. PartyUp says so, too, where it matters.
- **No**: not there, and the reason is next to it.
- **Next test build**: it didn't work on the real thing in 1.8.0-labs.1 or Manager 0.4.0-testing.1. It's fixed, and still has to be tried there again.

"Our tests" run on one Windows 11 PC. A first try on a real Steam Deck was on December 27, 2026. Linux is tested in Ubuntu with the real Steam helper and the real Manager, but without the game itself. Controllers, touch and the devices' sizes are made up in the tests.

## The builds

| Build | For | Gets its updates from |
|---|---|---|
| PartyUp, from the Manager or by hand | Windows x64, Linux x64, Steam Deck, Steam Machine, Windows handhelds | The Manager |
| Manager for Windows | Windows 10 and 11, x64 | Itself |
| Manager for Linux (AppImage) | Linux x64, SteamOS 3 | Itself |

It's one PartyUp for everything: the same files on every system, so people with different ones can be in one party.

## PartyUp

| | Windows PC | Linux PC | Steam Deck, Steam Machine | Windows handheld |
|---|---|---|---|---|
| Parties, invites, following, party chat | Yes | Next test build | Next test build | Not tested yet |
| Voice chat | Yes | Next test build | Next test build | Not tested yet |
| Party HUD, markers, pings, quick chat | Yes | Next test build | Next test build | Not tested yet |
| Finding servers, Sync and Join | Yes | Not tested yet | Not tested yet | Not tested yet |
| Private matches with friends over Steam | Yes | Next test build | Next test build | Not tested yet |
| Your own loadouts in private matches | Not tested with friends yet | Next test build | Next test build | Not tested yet |
| Frontier Defense | Not tested with friends yet | Not tested yet | Not tested yet | Not tested yet |
| Split screen | Yes, up to 4. When you start the game with Play or from Steam: next test build | Not tested yet | Not tested yet | Not tested yet |
| Split screen together with friends online | Not tested with friends yet | Next test build | Next test build | Not tested yet |
| Discord status, Ask to Join | Yes | Not tested yet. Needs the Manager | Not tested yet. Needs the Manager | Not tested yet |
| Spotify song and Jam link | Yes | Not tested yet. Needs the Manager | Not tested yet. Needs the Manager | Not tested yet |
| Large Layout, by itself on Auto | On when you turn it on | On when you turn it on | Yes, on a Steam Deck | Not tested yet |
| Controller, and touch in the Large Layout | Yes | Not tested yet | Touch: next test build | Not tested yet |
| Borderless, Audio Output | Yes | No: Proton and your desktop do that | No: Game Mode does that | Not tested yet |

Next to a Proton game, Discord and Spotify run outside of it. The Manager passes them on while you play, also with its window closed, and only on your own PC.

A party can have people on Windows and on Linux at the same time, from the next test build on. Not tested yet with real friends.

## Without the Manager

You can also put PartyUp into the game's Northstar folder by hand. Then everything in the table above works, except:

- **Discord and Spotify on Linux** need the Manager.
- **Setting up the game**, checking the PC, fixing problems and going back to an older version are things the Manager does. PartyUp in the game doesn't offer them.

r2modman and the Thunderstore Mod Manager leave out PartyUp's plugin, and FlightCore doesn't install mods that have one. The Manager can install into the profiles of the first two. New versions of PartyUp won't be on Thunderstore.

## The Manager

| | Windows | Linux PC | Steam Deck, Steam Machine | Windows handheld |
|---|---|---|---|---|
| Installs Northstar and PartyUp, updates, repairs | Yes | Yes, in Ubuntu | Installing: yes, on a Steam Deck | Not tested yet |
| Installs itself, and removes itself | Yes | Yes, in Ubuntu | Installing: yes, on a Steam Deck | Not tested yet |
| Mods, profiles, servers, versions | Yes | Yes, in Ubuntu | Not tested yet | Not tested yet |
| Thunderstore's install button | Yes | Yes, in Ubuntu | Not tested yet | Not tested yet |
| Starting the game through Steam | Yes | Not tested yet | Not tested yet | Not tested yet |
| PC Check | Yes | Yes, in Ubuntu | Not tested yet | Not tested yet |
| In Game Mode, with a controller or by touch | | | It opens, but it is too big for the screen: next test build | |
| In Desktop Mode, or with Wayland | | Next test build | Next test build | |

## How many can play in split screen

| Playing | Processor | Memory | Graphics memory |
|---|---|---|---|
| Alone on your screen | What Titanfall 2 needs | What Titanfall 2 needs | What Titanfall 2 needs |
| Split screen for 2 | 4 cores | 12 GB, better 16 GB | 4 GB |
| Split screen for 3 | 5 cores | 16 GB | 6 GB |
| Split screen for 4 | 6 cores | 16 GB | 8 GB |

PartyUp itself needs almost nothing extra. The numbers are for split screen, because every player gets their own picture. PartyUp checks your PC by itself and says how many can play. Closing other programs helps. What Titanfall 2 needs is on [EA's page](https://www.ea.com/games/titanfall/titanfall-2/pc-system-requirements).

- **Controllers for split screen:** one for each player.
- **Built-in graphics:** if the graphics are built into the processor, like in many laptops, they use the PC's memory: then it takes 16 GB for two, and 24 GB for three or four.
- **System:** Windows 10 or 11, 64-bit. Linux, the Steam Deck with 2 players and the Steam Machine with 4 are in testing. No ARM yet.
- **Frame rates** on other PCs haven't been tested yet. Split screen is only in the test version, 1.8.0.

PartyUp offers as many as fit. After a match in split screen it goes by what really happened there.

What all the copies of the game together really took:

| | Players | Memory | Graphics memory | |
|---|---|---|---|---|
| Windows PC, 64 GB, RTX 5070 | 4 | about 11 GB | about 6 GB | Measured here |
| Steam Machine | 4 | about 12 GB | about 7 GB | Not tested yet |
| Steam Deck | 2 | about 11 GB, with the graphics | | Not tested yet |

The numbers for the Steam Machine and the Steam Deck are from our Windows PC with as much memory and as many processor cores as they have. Its graphics card is faster, so how many pictures a second they really get is still open. With four players in Frontier Defense, 16 GB is just enough, so close other programs first.

What everybody plays: private matches and Frontier Defense, with friends online next to it. Not on public servers, because the others on your couch don't have an account there.
