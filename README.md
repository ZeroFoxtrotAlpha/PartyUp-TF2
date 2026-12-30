<p align="center"><img src="docs/images/icon.png" width="160" alt="PartyUp icon"></p>

# PartyUp

**Play Titanfall 2 with your Steam friends, and stay together from match to match.** PartyUp is free. It's a mod for [Northstar](https://northstar.tf/), the community's way to play Titanfall 2 online.

**[⬇ Download the PartyUp Manager](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/manager-0.3.0)** · [Website](https://zerofoxtrotalpha.github.io/PartyUp-TF2/) · [Wiki](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/wiki) · [Report a Problem](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/issues/new?template=bug_report.yml)

![The game's lobby with the Party menu and party chat](docs/images/1.7/lobby.jpg)

## What You Get

- **Invite Steam friends** from inside the game, up to 8 players
- **Your party follows its leader** from server to server
- **Find a server** with room for everyone
- **Private matches** on your own PC, with no router setup
- **Party chat and voice chat,** also across servers
- **Missing mods** for a server, installed without a restart
- **Discord:** friends can ask to join

## How to Get It

You need Titanfall 2 on Steam, and the EA app.

1. Download `PartyUp-Manager-0.3.0.exe` from [Manager 0.3.0](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/manager-0.3.0) and open it. If Windows says *"Windows protected your PC"*, click **More info → Run anyway**.
2. Click **Install Everything**. It gets Northstar, too.
3. Click **Play**, open **Party** in the game's menu and invite your friends.

Everyone in the party needs PartyUp. Other ways are under [Installing](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/wiki/Installing).

## What Your PC Needs

Split screen comes with 1.8.0 and needs a stronger PC than playing alone.

| Playing | Processor | Memory | Graphics Memory |
|---|---|---|---|
| Alone | 2 cores | 8 GB | 2 GB |
| Split screen for 2 | 4 cores | 12 GB, better 16 GB | 4 GB |
| Split screen for 3 | 5 cores | 16 GB | 6 GB |
| Split screen for 4 | 6 cores | 16 GB | 8 GB |

Windows 10 or 11 (64-bit) and 45 GB of disk space.
Graphics built into the processor: 16 GB for two, 24 GB for three or four.

## Coming January 10, 2027

**PartyUp 1.8.0** brings split screen, Frontier Defense, and the Steam Deck, Steam Machine and Linux. Split screen is for controllers only. There's a [test version](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/wiki/In-Testing) to try, and the [Roadmap](ROADMAP.md) has the rest.

## Known Problems

| Problem in 1.7.0 | What to Do |
|---|---|
| Friends' loadouts reset when a private match starts | Nothing helps for sure |
| **Connect with Password** shows no text box | Type the password anyway and press Enter |
| Somebody on your network can get into your private match without being in the party | Host only on a network you trust |
| The game crashes when it starts, after you picked **Borderless** | Delete `display.txt` in `%LOCALAPPDATA%\PartyUp` |

All four are fixed in 1.8.0. More help: [Troubleshooting](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/wiki/Troubleshooting).

## License

> PartyUp is free to use. You may not copy its code or files into other projects, change them, share your own version or sell it. Streams and videos are fine, also when they earn money. The full license below is what counts.

**[Full License](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/blob/1.8.0-labs.2/package/LICENSE.txt)**: PolyForm Strict 1.0.0, with an extra permission for streams and videos

New versions are closed source, since 1.8.0-labs.2 and Manager 0.4.0-testing.2. Older versions are open source ([MIT](LICENSE)), and that code gets no more updates. New versions aren't on Thunderstore. [License and Source](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/wiki/License-and-Source)

<details>
<summary>Credits</summary>

Made by **David Vernon** ([ZeroFoxtrotAlpha](https://github.com/ZeroFoxtrotAlpha)). Development is AI-assisted, given the size of the project.

Built with [rrplug](https://crates.io/crates/rrplug), Valve's Steamworks SDK and the [Opus](https://opus-codec.org) codec. The lobby menu is a changed copy of Northstar.Client's (MIT, R2Northstar), and `sh_postgame_data.gnut` replaces the game's script of that name. The manager uses [Barlow](https://github.com/jpt/barlow), [Chakra Petch](https://github.com/cadsondemak/Chakra-Petch) (SIL Open Font License) and [Lucide](https://lucide.dev) icons (ISC). Licenses: [`package/THIRD-PARTY.txt`](package/THIRD-PARTY.txt) and [`installer/assets/`](installer/assets/).

</details>

© 2026 David Vernon. Not affiliated with Respawn, EA, Valve, the Northstar team or any project on this page.
