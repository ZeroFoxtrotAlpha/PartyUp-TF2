# PartyUp Manager changelog

The PartyUp Manager has its own versions and releases (tags `manager-v<version>`), separate from the mod. See [docs/branches.md](../docs/branches.md).

## 0.1.0

First release of the standalone PartyUp Manager. It replaces the old per-version `PartyUp-Setup` exe.

- **Works with any PartyUp version.** Pick a channel on Home (Stable, Beta, Alpha, Labs, or any new one) and it installs the newest build from GitHub. Your pick is remembered. Offline: **Tools → Install from a zip file**.
- **One window** with tabs: **Home** (status, install / update / repair, launch Northstar), **Versions** (every channel with what's new), **Network** (Check My Network: UPnP, CGNAT, double NAT, IPv6, plus a one-click Windows Firewall rule for hosting), **Tools** (folders and logs, restore the previous version, change folder, manager update track, uninstall) and **Labs & bug reports** (bug report zip, leave Labs). Closing the window closes the manager.
- **First run installs PartyUp** on your channel straight away, closing Titanfall 2 first if you say so. A copy downloaded with "labs", "alpha" or "beta" in its name starts on that channel.
- **Safe installs:** the version you had is kept as a backup and put back automatically if an install fails; **Tools → Restore it** goes back by hand. Saved groups and settings are kept.
- **Updates itself** from manager releases on GitHub. **Tools → Manager updates** picks Stable or Testing.
- Finds Titanfall 2 in Steam (every library), the EA app and Origin.
- Versions sort properly (`labs.2` after `labs.1`, `rc` after `beta`), so pre-release updates are offered correctly.
- Background work with an activity log; progress never locks the window.
- Command line for scripts: `/install`, `/update`, `/uninstall`, `/zip <file>`, `/channel <name>`, `/path <folder>`, `/quiet`, `/manager`.
