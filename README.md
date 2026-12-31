<p align="center"><img src="docs/images/icon.png" width="160" alt="PartyUp icon"></p>

# PartyUp

**Play Titanfall 2 with your Steam friends, and stay together from match to match.** PartyUp is free. It's a mod for [Northstar](https://northstar.tf/), the community's way to play Titanfall 2 online.

**[⬇ Download the PartyUp Manager](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/manager-0.4.0)** · [Website](https://zerofoxtrotalpha.github.io/PartyUp-TF2/) · [Wiki](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/wiki) · [Report a Problem](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/issues/new?template=bug_report.yml) · [Roadmap](ROADMAP.md) · [Changelog](package/CHANGELOG.md)

> **You're on `labs`, for experiments and playtests, which may not work at all.** Right now it's the same as [1.8.0](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/1.8.0) on [`main`](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/tree/main).

![The game's lobby with the Party menu and party chat](docs/images/1.7/lobby.jpg)

## What You Get

- **Invite Steam friends** from inside the game, up to 8 players
- **Your party follows its leader** from server to server
- **Find a server** with room for everyone
- **Private matches** on your own PC, with no router setup
- **Party chat and voice chat,** also across servers
- **Missing mods** for a server, installed without a restart
- **Discord:** friends can ask to join
- **Split screen** for up to four on one PC or Steam Machine, two on a Steam Deck, with a controller each
- **Frontier Defense** in private matches
- **Steam Deck, Steam Machine and Linux**
- **Controllers and touch** on every page

## How to Get It

You need Titanfall 2 on Steam, and the EA app.

1. Download `PartyUp-Manager-0.4.0.exe` from [Manager 0.4.0](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/manager-0.4.0) and open it. If Windows says *"Windows protected your PC"*, click **More info → Run anyway**.
2. Follow **Home**. It gets Northstar and PartyUp.
3. Click **Play**, open **Party** in the game's menu and invite your friends.

**Steam Deck and Linux:** run this in a terminal. On a Steam Deck, use Desktop Mode and open Konsole.

```
curl -fsSL https://zerofoxtrotalpha.github.io/PartyUp-TF2/install.sh | sh
```

Then press Play on Titanfall 2 in Steam.

**Already have PartyUp?** Open the PartyUp Manager. **Home** offers the update.

Everyone in the party needs PartyUp. Other ways are under [Installing](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/wiki/Installing).

## What Your PC Needs

Split screen needs a stronger PC than playing alone.

| Playing | Processor | Memory | Graphics Memory |
|---|---|---|---|
| Alone | 2 cores | 8 GB | 2 GB |
| Split screen for 2 | 4 cores | 12 GB, better 16 GB | 4 GB |
| Split screen for 3 | 5 cores | 16 GB | 6 GB |
| Split screen for 4 | 6 cores | 16 GB | 8 GB |

Windows 10 or 11 (64-bit) and 45 GB of disk space.
Graphics built into the processor: 16 GB for two, 24 GB for three or four.

## Known Problems

- With four players on 16 GB, close other programs first. After a crash, coming back can take more than a minute and a half.
- On Linux with three or four players on 16 GB, a player whose game crashed may not get back in.
- A Steam Deck that has been on for days may not have enough free memory for player two. Restart it.
- After a crash, players two to four may see blurry textures.
- With a Steam Deck and a Steam Machine on at the same time, Steam may offer to stream PartyUp Manager. Use the entry with the small icon.
- In Frontier Defense, no mortar Titans come on Rise.
- Guests see the difficulties of Frontier Defense in grey. The host can pick them all. A fix is planned.

More help: [Troubleshooting](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/wiki/Troubleshooting).

## License

> PartyUp is free to use. You may not copy its code or files into other projects, change them, share your own version or sell it. Streams and videos are fine, also when they earn money. The full license below is what counts.

**[Full License](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/blob/main/package/LICENSE.txt)**: PolyForm Strict 1.0.0, with an extra permission for streams and videos

New versions are closed source, since 1.8.0-labs.2 and Manager 0.4.0-testing.2. Older versions are open source ([MIT](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/blob/1.8.0-labs.1/LICENSE)), and that code gets no more updates. New versions aren't on Thunderstore. [License and Source](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/wiki/License-and-Source)

<details>
<summary>Credits</summary>

Made by **David Vernon** ([ZeroFoxtrotAlpha](https://github.com/ZeroFoxtrotAlpha)). Development is AI-assisted, given the size of the project.

Built with [rrplug](https://crates.io/crates/rrplug), Valve's Steamworks SDK and the [Opus](https://opus-codec.org) codec. The lobby menu is a changed copy of Northstar.Client's, and parts of Frontier Defense come from Northstar.CustomServers (both MIT, R2Northstar). `sh_postgame_data.gnut` replaces the game's script of that name. The manager uses [Barlow](https://github.com/jpt/barlow), [Chakra Petch](https://github.com/cadsondemak/Chakra-Petch) (SIL Open Font License) and [Lucide](https://lucide.dev) icons (ISC). Licenses: [`package/THIRD-PARTY.txt`](package/THIRD-PARTY.txt) and [`installer/THIRD-PARTY.txt`](installer/THIRD-PARTY.txt).

</details>

© 2026 David Vernon. PartyUp is not endorsed by or affiliated with EA or its licensors. It also isn't affiliated with Valve, the Northstar team or any project on this page.
