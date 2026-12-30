<p align="center"><img src="docs/images/icon.png" width="160" alt="PartyUp icon"></p>

# PartyUp 1.8.0 Test Version

**Play Titanfall 2 with your Steam friends, and try 1.8.0 before January 10, 2027.** PartyUp is free. This version may break. For everyday play, get [1.7.0](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/1.7.0).

**[⬇ PartyUp 1.8.0-labs.2](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/1.8.0-labs.2)** · [Website](https://zerofoxtrotalpha.github.io/PartyUp-TF2/) · [Wiki](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/wiki) · [Report a Problem](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/issues/new?template=bug_report.yml)

![Four players in split screen](docs/images/1.8/split-screen.jpg)

## How to Try It

You need Titanfall 2 on Steam, and the EA app.

**Windows**

1. Get [PartyUp Manager 0.4.0-testing.2](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/manager-0.4.0-testing.2). If you have 0.3.0, set **Tools → Manager Updates** to **Testing** and update it on Home.
2. Set **Versions → PartyUp Versions** to **Labs**.

**Steam Deck and Linux:** run this in a terminal. On a Steam Deck, use Desktop Mode and open Konsole.

```
curl -fsSL https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/download/manager-0.4.0-testing.2/install-testing.sh | sh
```

**To go back,** set both to **Stable**. On Linux there's no stable version yet: **Tools → Uninstall PartyUp** in the Manager takes it out again.

## What's New

- **Split screen** for up to four players, two on a Steam Deck. Everybody presses **Start** on their own controller. Controllers only.
- **Frontier Defense** on eight maps
- **Steam Deck, Steam Machine and Linux**
- **Controllers and touch** on every page
- **Private matches:** your loadouts stay, and only your party gets in

Split screen with friends online needs 1.8.0 on both sides. All changes: [PartyUp](package/CHANGELOG.md) and [Manager](installer/CHANGELOG.md).

## What Your PC Needs

| Playing | Processor | Memory | Graphics Memory |
|---|---|---|---|
| Alone | 2 cores | 8 GB | 2 GB |
| Split screen for 2 | 4 cores | 12 GB, better 16 GB | 4 GB |
| Split screen for 3 | 5 cores | 16 GB | 6 GB |
| Split screen for 4 | 6 cores | 16 GB | 8 GB |

Windows 10 or 11 (64-bit) and 45 GB of disk space.
Graphics built into the processor: 16 GB for two, 24 GB for three or four.

## By Design

- **Split screen has one microphone:** player one's.
- **Frontier Defense has no Titan progression.** You have every upgrade from the first wave on.

## Known Problems

- **Split screen in a friend's match:** after a lost connection, players two to four can take up to three minutes to return. Don't remove them. Fixed in 1.8.0, January 10.
- With four players on 16 GB, returning after a crash can take over 90 seconds.
- On Linux with three or four players on 16 GB, a crashed player may not return.
- In Frontier Defense, no mortar Titans come on Rise.

## Help Test

[What You Can Help Test](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/wiki/In-Testing), then [tell us how it went](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/issues/new?template=bug_report.yml).

## License

> PartyUp is free to use. You may not copy its code or files into other projects, change them, share your own version or sell it. Streams and videos are fine, also when they earn money. The full license below is what counts.

**[Full License](package/LICENSE.txt)**

This version is closed source. Older versions are [open source (MIT)](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/blob/1.8.0-labs.1/LICENSE), with no more updates. [License and Source](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/wiki/License-and-Source)

<details>
<summary>Credits</summary>

Made by **David Vernon** ([ZeroFoxtrotAlpha](https://github.com/ZeroFoxtrotAlpha)). Development is AI-assisted, given the size of the project.

Built with [rrplug](https://crates.io/crates/rrplug), Valve's Steamworks SDK and the [Opus](https://opus-codec.org) codec. The lobby menu is a changed copy of Northstar.Client's (MIT, R2Northstar), and `sh_postgame_data.gnut` replaces the game's script of that name. The manager uses [Barlow](https://github.com/jpt/barlow), [Chakra Petch](https://github.com/cadsondemak/Chakra-Petch) (SIL Open Font License) and [Lucide](https://lucide.dev) icons (ISC). Licenses: [`package/THIRD-PARTY.txt`](package/THIRD-PARTY.txt) and [`installer/THIRD-PARTY.txt`](installer/THIRD-PARTY.txt).

</details>

© 2026 David Vernon. Not affiliated with Respawn, EA, Valve, the Northstar team or any project on this page.
