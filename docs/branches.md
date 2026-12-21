# Branches, channels and releases

PartyUp has two things that ship separately: **the mod** (scripts, plugin, Steam helper) and **the PartyUp Manager** (the Windows app that installs, updates and checks the mod). Each has its own branches and its own release tags.

## The mod

| Branch | Channel | What it is | Tag | Release |
|---|---|---|---|---|
| `main` | **Stable** | The stable release. What everyone should use. | `1.6.0` | Normal release ("Latest"), Thunderstore |
| `beta` | **Beta** | Should work, but isn't stable yet and may have bugs | `1.6.0-beta.1` | Pre-release |
| `alpha` | **Alpha** | Less aggressive test branch: newer features, lightly tested | `1.6.0-alpha.1` | Pre-release |
| `labs` | **Labs** | Experiments and playtests. May not work at all | `1.6.0-labs.1` | Pre-release, invited testers |

- Each release attaches the package zip: `PartyUp-<tag>.zip` (the name must start with `PartyUp-`).
- **Set the release's target to the matching branch**, so GitHub's "Source code" download matches the build.
- Only stable releases go to Thunderstore. It has no pre-releases, so anything uploaded there is live for everyone.
- Work flows upward: `labs` → `alpha` → `beta` → `main`, merging when a build has earned it.

## The PartyUp Manager

| Branch | Track | What it is | Tag | Release |
|---|---|---|---|---|
| `manager-stable` | **Stable** | Released manager versions | `manager-v0.1.0` | Normal release |
| `manager-testing` | **Testing** | Unstable or experimental manager builds | `manager-v0.2.0-testing.1` | Pre-release |

- Each manager release attaches one file: `PartyUp-Manager-<version>.exe` (for example `PartyUp-Manager-0.1.0.exe`).
- The manager isn't tied to a mod version. It installs whatever mod channel the user picks, from GitHub or a zip file.
- **It updates itself** from manager releases only (tags starting with `manager-`). Stable-track users get stable manager releases. Users who pick **Tools → Manager updates → Testing** also get testing builds, and any newer stable one.
- Mod releases can attach a copy of the manager for convenience (for example `PartyUp-Manager-0.1.0-labs.exe` on a Labs release). A copy named with `labs`, `alpha` or `beta` starts on that mod channel the first time it runs. These copies are never used for self-updates.
- Manager work starts on `manager-testing`, moves to `manager-stable` when it's proven, and is merged into the mod branches from there.

## Version numbers

Versions sort like semantic versions: `1.5.0` > `1.5.0-rc.1` > `1.5.0-labs.2` > `1.5.0-labs.1`, and numbers compare as numbers (`labs.10` > `labs.9`). Any new pre-release word (for example `-rc.1`) becomes its own channel in the manager automatically.

Use a number after the channel word (`-beta.1`, not `-beta`), so later builds of the same version sort after earlier ones.
