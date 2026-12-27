# Branches, channels and releases

PartyUp has two things that ship separately: **the mod** (scripts, plugin, Steam helper) and **the PartyUp Manager** (the app for Windows and Linux that installs, updates and checks the mod). Each has its own branches and its own release tags.

## The mod

| Branch | Channel | What it is | Tag | Release |
|---|---|---|---|---|
| `main` | **Stable** | The stable release. What everyone should use. | `1.7.0` | Normal release ("Latest") |
| `beta` | **Beta** | Should work, but isn't stable yet and may have bugs | `1.8.0-beta.1` | Pre-release |
| `alpha` | **Alpha** | Less aggressive test branch: newer features, lightly tested | `1.8.0-alpha.1` | Pre-release |
| `labs` | **Labs** | Experiments and playtests. May not work at all | `1.8.0-labs.1` | Pre-release, invited testers |

- Each release attaches the package zip: `PartyUp-<tag>.zip` (the name must start with `PartyUp-`).
- **Start `package/CHANGELOG.md` with the full tag** (`## 1.8.0-labs.1`). `manifest.json` can only hold `1.8.0`, so the manager reads that heading to tell a test build from a release.
- **Set the release's target to the matching branch**, so GitHub's "Source code" download matches the build.
- **The next test build is closed source.** From then on, these branches have the README, the changelogs, pictures, documents and licenses, and no new source. The open versions stay here, in the history and under their tags.
- New versions don't go to Thunderstore. PartyUp 1.7.0 is the last one there.
- Work flows upward: `labs` → `alpha` → `beta` → `main`, merging when a build has earned it.
- The manager lists Beta, Alpha and Labs only while they have a build that's newer than stable.
- After a stable release, every branch is brought up to it. A branch without a test build of its own is the same as `main`.

## The PartyUp Manager

| Branch | Track | What it is | Tag | Release |
|---|---|---|---|---|
| `manager-stable` | **Stable** | Released manager versions | `manager-0.3.0` | Normal release |
| `manager-testing` | **Testing** | Unstable or experimental manager builds | `manager-0.4.0-testing.1` | Pre-release |

- Each manager release attaches two files: `PartyUp-Manager-<version>.exe`, and for Linux `PartyUp-Manager-x86_64.AppImage`. That one has no version in its name, and `install.sh` only finds it under exactly this.
- `docs/install.sh` is the one-command install for Linux. It only works once it's on `main` (that's the website) and a stable manager release has the AppImage.
- A testing release also attaches `install-testing.sh`, which `tools/build.py` makes from it. It gets the newest manager for testing and PartyUp from Labs, and stays there for updates. The command goes in the release's notes. The usual command brings you back to stable:

  ```
  curl -fsSL https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases/download/manager-0.4.0-testing.1/install-testing.sh | sh
  ```
- The manager isn't tied to a mod version. It installs whatever mod channel the user picks, from GitHub or a zip file.
- **It updates itself** from manager releases only (tags starting with `manager-`). Stable-track users get stable manager releases. Users who pick **Tools → Manager Updates → Testing** also get testing builds, and any newer stable one.
- Mod releases can attach a copy of the manager for convenience (for example `PartyUp-Manager-0.3.0-labs.exe` on a Labs release). A copy named with `labs`, `alpha` or `beta` starts on that mod channel the first time it runs. These copies are never used for self-updates.
- Manager work starts on `manager-testing`, moves to `manager-stable` when it's proven, and is merged into the mod branches from there.

## Version numbers

Versions sort like semantic versions: `1.5.0` > `1.5.0-rc.1` > `1.5.0-labs.2` > `1.5.0-labs.1`, and numbers compare as numbers (`labs.10` > `labs.9`). Any new pre-release word (for example `-rc.1`) becomes its own channel in the manager automatically.

Use a number after the channel word (`-beta.1`, not `-beta`), so later builds of the same version sort after earlier ones.

A test build has its full number as the first heading of its changelog. The manager has it in `installer/Cargo.toml` and `installer/Cargo.lock`, too, and doesn't build if they differ.

## The website

[zerofoxtrotalpha.github.io/PartyUp-TF2](https://zerofoxtrotalpha.github.io/PartyUp-TF2/) is `docs/index.html` on `main`. After a stable release, update its version numbers, the download link, the comparison and the line count. The READMEs and the wiki (How It Compares, Credits) have the same comparison and line count.
