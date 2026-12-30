<p align="center"><img src="docs/images/icon.png" width="160" alt="PartyUp icon"></p>

# PartyUp Manager Test Version

**One app that sets up Titanfall 2 for PartyUp, and starts it.** It installs Northstar, PartyUp and your mods on Windows and Linux. This test version may break. For everyday use, get [Manager 0.3.0](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/manager-0.3.0).

**[⬇ Manager 0.4.0-testing.2](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/tag/manager-0.4.0-testing.2)** · [Website](https://zerofoxtrotalpha.github.io/PartyUp-TF2/) · [Wiki](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/wiki) · [Report a Problem](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/issues/new?template=bug_report.yml)

![The PartyUp Manager's first page](docs/images/manager/home.jpg)

## How to Try It

You need Titanfall 2 on Steam, and the EA app. The Manager doesn't install those.

**Windows**

1. Download `PartyUp-Manager-0.4.0-testing.2.exe` and open it. If Windows says *"Windows protected your PC"*, click **More info → Run anyway**. If you have 0.3.0, set **Tools → Manager Updates** to **Testing** and update it on Home.
2. To get PartyUp 1.8.0 with it, set **Versions → PartyUp Versions** to **Labs**.

**Steam Deck and Linux:** run this in a terminal. On a Steam Deck, use Desktop Mode and open Konsole. It only changes things in your home folder.

```
curl -fsSL https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/download/manager-0.4.0-testing.2/install-testing.sh | sh
```

**To go back,** set **Tools → Manager Updates** to **Stable**. On Linux there's no stable version yet: **Tools → Uninstall PartyUp** in the Manager takes it out again.

## What's New

- **Installs itself** into your Start menu, without admin rights
- **Home** shows the one thing to do next
- **Fix Problems** repairs what's broken
- **PC Check** says how many can play split screen
- **Uninstall** shows what goes and what stays
- **Linux, Steam Deck and Steam Machine,** with one command
- **Mods:** profiles, mods from a file, GitHub or GitLab, other Northstar versions
- **Controller and touch** on every page

All changes are in the [changelog](installer/CHANGELOG.md). How it compares with other installers: [How It Compares](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/wiki/How-It-Compares).

## What It Needs

Windows 10 or 11 (64-bit), Linux, or SteamOS. ARM devices don't work yet.

## Help Test

[What You Can Help Test](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/wiki/In-Testing), then [tell us how it went](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/issues/new?template=bug_report.yml).

## License

> PartyUp is free to use. You may not copy its code or files into other projects, change them, share your own version or sell it. Streams and videos are fine, also when they earn money. The full license below is what counts.

**[Full License](package/LICENSE.txt)**

This version is closed source. Versions up to PartyUp 1.8.0-labs.1 and Manager 0.4.0-testing.1 are [open source (MIT)](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/blob/1.8.0-labs.1/LICENSE), with no more updates. [License and Source](https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/wiki/License-and-Source)

<details>
<summary>Credits</summary>

Made by **David Vernon** ([ZeroFoxtrotAlpha](https://github.com/ZeroFoxtrotAlpha)). Development is AI-assisted, given the size of the project.

Built with [rrplug](https://crates.io/crates/rrplug), Valve's Steamworks SDK and the [Opus](https://opus-codec.org) codec. PartyUp's lobby menu is a changed copy of Northstar.Client's (MIT, R2Northstar), and `sh_postgame_data.gnut` replaces the game's script of that name. The Manager uses [Barlow](https://github.com/jpt/barlow), [Chakra Petch](https://github.com/cadsondemak/Chakra-Petch) (SIL Open Font License) and [Lucide](https://lucide.dev) icons (ISC). Licenses: [`package/THIRD-PARTY.txt`](package/THIRD-PARTY.txt) and [`installer/THIRD-PARTY.txt`](installer/THIRD-PARTY.txt).

</details>

© 2026 David Vernon. Not affiliated with Respawn, EA, Valve, the Northstar team or any project on this page.
