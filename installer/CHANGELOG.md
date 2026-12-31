# PartyUp Manager changelog

The PartyUp Manager has its own versions and releases (tags `manager-<version>`), separate from the mod. See [docs/branches.md](../docs/branches.md).

## 0.4.0

Everything that changed since 0.3.0. Works together with PartyUp 1.8.0.

**Please Update**
- **Update now.** Manager 0.3.0, 0.4.0-testing.1 and older didn't check synced mods strictly enough: somebody else's mod could put a program on your PC. This version closes that.

**License**
- The Manager is free. It's closed source since 0.4.0-testing.2. Its Licenses page shows the license first. Versions up to 0.4.0-testing.1 stay under the MIT License.

**Install, Repair and Uninstall**
- **It installs itself.** Open the download once, and the Manager is in your Start menu like any other program. Updates replace it in the same place. It needs no admin rights.
- **One next step.** Home always shows the one thing to do next, with one button, from a new PC to being in the game. It goes on by itself when a step is done.
- Northstar, PartyUp and the Manager each have their own **Update** button on Home.
- **Fix Problems** checks everything and repairs what's broken: Northstar, PartyUp, the game's start settings, and what split screen needs. It can turn on Steam Input for Titanfall 2 if a controller needs it.
- If a player can't start in split screen, a button in the game's lobby opens the Manager, and it looks for the problem right away.
- **PC Check** says how many players split screen can take on your PC. Nothing is sent anywhere.
- **Uninstall** has a page of its own, and shows what goes and what stays. Remove only PartyUp, or put Titanfall 2 back to normal, with or without keeping your settings.
- Every message says what happened and what to do. The technical part is behind Details.

**Playing**
- **Play goes through Steam,** so you have Steam's overlay. If Steam can't start the game, Play starts it the way it did before.
- **Let Steam Start Northstar** in Tools: Steam no longer asks before every start, and its own Play button starts Northstar, too.
- **Official Game,** with the arrow next to Play, starts Titanfall 2 without Northstar. Play remembers what you picked.
- Pressing Play twice doesn't start the game twice.
- **Launch Options** in Tools, for things like -novid.
- **Controller Layouts** in Tools puts PartyUp on the back buttons of a Steam Deck or a controller.
- Opened from the game, the Manager comes to the front, and there's never a second one.

**Mods**
- **Profiles:** named lists of which mods are on. Switch on the Mods page or next to Play.
- **Mods from a file, GitHub or GitLab,** with updates. You can also drop a zip on the window.
- **Move in** from r2modman or Thunderstore Mod Manager, with your mods and their settings. Nothing changes over there.
- **Every Northstar version** on Versions, older ones and release candidates included. It says so if PartyUp was never tried with one.
- **Install with Mod Manager** on Thunderstore's website can open the Manager. It's a switch in Tools.
- PartyUp's Frontier Defense has a switch of its own. If it ever keeps the game from loading, you only switch off that one.

**Controller, Touch and Screen**
- Every page works with a controller and by touch, on Windows, too. Steam's keyboard opens when you pick a text box.
- **Large Layout** in Tools makes everything bigger, for touch or a TV. **Streamer Mode** hides your friends' names. Both are the same as in the game.
- Pages fit on Windows at 150 and 200 percent.
- Screen readers can read and use the whole window.

**Steam Deck and Linux**
- The Manager runs on Linux. One command installs it, puts it in your Steam library, and sets up the game with GE-Proton, Northstar and PartyUp. After that you can play from Game Mode.
- It keeps GE-Proton up to date.
- It connects the game with Discord and Spotify while you play, with its window open or closed. That stays on your PC.

**Safer**
- When an update, or something a mod needs, comes with a plugin, the Manager says so, too. A plugin is a program that runs on your PC. It installs nothing before you say yes.
- Joining a server never installs a mod with a plugin. It says who made it, and how to install it yourself.
- Downloads are checked against the checksum GitHub lists.
- An install, update or removal that's cut off is finished the next time you open the Manager.

**Fixed**
- If you move the game to another drive, the Manager finds it again.
- A PartyUp you unpacked by hand straight into R2Northstar no longer loads twice. Installing or updating moves it into the backup.
- New versions show up while the window stays open.
- If GitHub doesn't answer, it tries a second time.
- If its window can't open, it says what you can do.
- Cancel while the game joins a server could, very rarely, make the game close.
- A join could close the game while another program had the request open.
- On Windows, parts of the Manager could keep running after you closed it.

## 0.3.0

Everything that changed since 0.2.1. Works together with PartyUp 1.7.0.

**New**
- **New window.** Sidebar with Play always at the bottom, a new Home, progress for every download, Cancel, and pop-up notices. It remembers its size.
- **Servers.** Who's playing what on Northstar right now, with search, mode and region filters, and the mods each server needs.
- **Join** gets the mods you're missing from Thunderstore, turns them on and joins. With PartyUp 1.7.0 it works while the game is open, and your party follows. Without it, or for a mod with a plugin, the game restarts.
- **Mods.** Browse Thunderstore's Northstar mods and install them with everything they need. Update one or all, switch on and off, go to an older version, remove (with Undo).
- **Home** shows how many pilots are online, the busiest servers, which Steam friends are in Titanfall 2, and where you and your party are while you play.
- **Says which mod broke the game.** If a mod keeps the game's menus or a match from loading, Home names it. For PartyUp there's a button to go back to the version you had, and any other mod can be switched off right there. A PartyUp build that didn't load isn't offered as an update again.
- **Playing With:** use your Titanfall 2 folder or an r2modman / Thunderstore Mod Manager profile, for Play, Join and Mods.
- **Back to Game** brings Titanfall 2 to the front, and **PartyUp Manager** on the game's Party page opens this window.
- F5 refreshes, Ctrl+1 to Ctrl+7 switch pages, Esc closes details.

**Changed**
- Network checks by itself when you open it, and no longer shows your PC's address.
- Nothing is downloaded while you play. The manager can minimize when the game starts.
- Waits until Titanfall 2 has really closed before it changes files, and says so if it doesn't close.
- If an update or a restore can't finish, for example because a file is in use, you keep the version and the backup you had.
- Opening the manager a second time brings up the window that's already open.
- Release dates are in your own time zone.
- Updating Northstar keeps its Discord status off if you picked **PartyUp Only** in Party Settings. Removing PartyUp or switching it off turns Northstar's status back on.

**Fixed**
- r2modman and Thunderstore Mod Manager profiles were never found.
- Launching a profile whose path has a space in it, which is every Thunderstore Mod Manager profile, used the wrong folder.
- Switching a mod on or off could make Northstar throw away its mod list if that file didn't exist yet.

**Good to know**
- No ping in the server list: Northstar doesn't give out server addresses until you join.

## 0.3.0-testing.6

Works together with PartyUp 1.7.0-labs.5.

- **Says which mod broke the game.** If a mod keeps the game's menus or a match from loading, Home names it. For PartyUp there's a button to go back to the version you had, and any other mod can be switched off right there.
- A PartyUp build that didn't load on your PC isn't offered as an update again. You can still install it on Versions.

## 0.3.0-testing.5

Works together with PartyUp 1.7.0-labs.4.

- **Fixed: "Couldn't join" after you got in.** Servers with long names weren't recognized, so the join looked like it had timed out. Servers also shows which one you're on again.
- **Home knows private matches.** It says whether you're in your own or your party leader's, and whether your party can get in.
- As party leader, Home shows how many still have to ready up before you can pick a server.
- Release dates are in your own time zone.
- Network Check has the same name as in the game, and no longer shows your PC's address.

## 0.3.0-testing.4

Works together with PartyUp 1.7.0-labs.3.

- **Servers that need mods don't restart the game anymore.** With PartyUp 1.7.0-labs.3 or newer, Titanfall 2 gets the mods, turns them on and joins while it runs, so you stay in your party. A mod with a plugin still needs a restart.
- **The same words and filters as in the game.** Sync and Join, Browse Servers, Hide Empty, and Hide Full, which becomes Room for your whole party while you're in one.
- **PartyUp Manager** under Help and Tools on the game's Party page opens this window.
- Updating Northstar keeps its Discord status off if you picked **PartyUp Only** in Party Settings. Removing PartyUp or switching it off turns Northstar's status back on.

## 0.3.0-testing.3

Works together with PartyUp 1.7.0-labs.2.

- **Fixed: joining a server broke the game's menus** ("COMPILE ERROR" in PartyUp Manager Join). The manager removes the faulty script when it opens.
- **Join works while Titanfall 2 is open.** With PartyUp 1.7.0-labs.2 or newer, the game goes straight to the server and your party follows. In a match it asks before you leave. A server that needs other mods still restarts the game.
- PartyUp also does the joining when the game starts, so nothing extra is installed for it. An older PartyUp still gets the small script, which is removed after the game closes.
- **Home** shows where you are (lobby, private match or server) and who's in your party. If a join fails, a notice says why.
- **Back to Game** brings Titanfall 2 to the front.
- Servers says so when only your party leader can pick, when someone still has to ready up, and when your party won't fit.
- Stays out of the way while you play: nothing is downloaded, and it only checks now and then whether the game is still open.
- Waits until Titanfall 2 has really closed before it changes files, and says so if it doesn't close.
- If an update or a restore can't finish, for example because a file is in use, you keep the version and the backup you had.
- Opening the manager a second time brings up the window that's already open.
- **Network** checks by itself when you open it, and you can keep using the manager while it does.

## 0.3.0-testing.2

- Has the fixes from 0.2.1. Home reads PartyUp's full version from the installed files, so an unreleased build shows as unreleased, and a beta, alpha or Labs build is pointed out when it isn't from the channel you picked. Test builds installed from a zip file get offered the finished version.
- **Check for Updates** on Home, next to Your Setup. It checks everything there again, finds Titanfall 2 if it moved, and refreshes servers and mods too.
- Versions says so when the build you have isn't released.
- Home no longer shows a check mark before the first online check has answered.

## 0.3.0-testing.1

Not released on its own; everything here is in 0.3.0-testing.2.

New look, a server list, and a full mod manager. Not tried on Windows or in the game yet, so expect rough edges.

**New**
- **New window.** Sidebar with Play always at the bottom, a proper Home, progress for every download, Cancel, and pop-up notices. It remembers its size.
- **Servers.** Who's playing what on Northstar right now, with search, mode and region filters. Pick a server to see the mods it needs. **Join** gets the missing ones from Thunderstore in the exact version, switches off what the server doesn't allow, starts the game and joins. The next normal Play puts your mods back the way they were.
- **Mods.** Browse Thunderstore's Northstar mods and install them with everything they need. Update one or all, switch on and off, go to an older version, remove (with Undo).
- **Home** shows how many pilots are online, the busiest servers, and which Steam friends are in Titanfall 2.
- **Playing With:** use your Titanfall 2 folder or an r2modman / Thunderstore Mod Manager profile, for Play, Join and Mods.
- **Tools:** the manager can minimize when the game starts.
- F5 refreshes, Ctrl+1 to Ctrl+7 switch pages, Esc closes details.

**Fixed**
- r2modman and Thunderstore Mod Manager profiles were never found (the manager looked in the wrong folder).
- Launching a profile whose path has a space in it, which is every Thunderstore Mod Manager profile, used the wrong folder.
- Switching a mod on or off could make Northstar throw away its mod list if that file didn't exist yet.

**Good to know**
- No ping in the server list: Northstar doesn't give out server addresses until you join.
- Joining a server uses a small script mod that's only there for that launch. If a join goes wrong, press Play instead; that removes it.

## 0.2.1

- Fixed Home showing a test build as **OK** and "stable channel". It reads the full version from the installed files now (`1.7.0-labs.1`, not `1.7.0`), and a build that isn't on GitHub shows as **Unreleased**. A beta, alpha or Labs build shows its channel unless that's the channel you picked.
- Fixed test builds installed from a zip file never being offered the finished version.
- Versions, Mods, Tools and bug reports show the full version too.
- New **Check for Updates** button on Home. It checks everything on the list again.

## 0.2.0

First stable release since 0.1.0. Everything from the 0.2.0 testing builds:

- New Home: a checklist of Steam, the EA app, Titanfall 2, Northstar, PartyUp and the manager. Install Everything / Update Everything does Northstar, PartyUp and the manager in one click. Play starts Steam and the EA app if needed, then the game.
- Installs and updates Northstar itself, so FlightCore isn't needed.
- Mods tab: installed mods in the game folder and in r2modman / Thunderstore Mod Manager profiles.
- Versions: pick your PartyUp channel there, and install any release from All Versions, older ones included.
- Tools → Folders: set the Titanfall 2 folder, and point to steam.exe or EADesktop.exe if they aren't found.
- Network tab checks the Steam relay instead of ports and UPnP, and removes the old UDP 37015 firewall rule.
- Updating the manager removes old copies of itself.
- Fixed Northstar downloads getting cut off on slower connections.
- Title Case across the menus.

## 0.2.0-testing.7

- **Fixed: "The Northstar download isn't a zip file (Could not find EOCD)".** Downloads had a two-minute limit for the whole file, so a big download like Northstar could arrive cut short on a slower connection. Now only a stalled connection times out, a download that arrives short is reported as cut off (with how much arrived), and Northstar's download is tried a second time before giving up.

## 0.2.0-testing.6

- **Updating cleans up old managers.** Every time it starts, the manager removes older copies of itself from its folder (`PartyUp-Manager-<version>.exe` for its own version or older, a browser's `(1)` copies, and leftovers from an update), and keeps trying for a minute while the old one closes. Newer copies, channel-named copies (`...-labs.exe`) and anything else in the folder are left alone.

## 0.2.0-testing.5

- **New Home: one click to install, one click to play.** Home is now a checklist of everything PartyUp needs: Steam, the EA app, Titanfall 2, Northstar, PartyUp and the manager itself, each marked OK, Missing or Update. Steam and the EA app show whether they're running, with **Start** buttons.
  - **Install Everything / Update Everything** installs or updates Northstar and PartyUp in one go, and updates the manager last (it restarts into the new version). It doesn't install Steam or the EA app.
  - **Play** starts Steam and the EA app if they're closed, then Titanfall 2 with Northstar. It's the only launch button: **Launch with Steam** is gone, here and on the Mods tab.
  - No Titanfall 2 yet: **Install in Steam** opens its install page in Steam.
- **First run installs everything:** a new install (no Northstar or no PartyUp in the Titanfall 2 folder) installs Northstar and PartyUp once GitHub answers.
- **Tools → Folders:** choose the Titanfall 2 folder, and point the manager to steam.exe or EADesktop.exe (or Origin.exe) if they're installed somewhere it can't find. **Reset** goes back to finding them on its own.
- **When GitHub can't be reached,** Home says so instead of "up to date", and points to Tools → Install from a Zip File.
- A leftover PartyUp helper no longer counts as the game running, and an update that's only for the manager doesn't ask you to close the game.
- The PartyUp channel picker moved to the top of **Versions**.
- **Mod managers** is now **Mods**, and its description wraps instead of being cut off.
- Title Case for every tab, heading, button and window title.
- The window opens a bit larger.

## 0.2.0-testing.4

- **Install and update Northstar** from the manager, like FlightCore: **Tools** shows the installed and newest Northstar with **Install / Update / Repair Northstar**, and Home shows the Northstar version with an install or update button when one is needed. It downloads the newest Northstar release from GitHub, replaces Northstar's own mods, and keeps your other mods, PartyUp and `ns_startup_args.txt`. A Titanfall 2 folder without Northstar can now be picked.
- **Go back to an older PartyUp:** **Versions → All versions** lists every release with **Install**, **Update**, **Downgrade** or **Reinstall**.
- **Go back to the stable manager:** setting **Tools → Manager updates** to Stable on a testing manager offers the newest stable manager on Home, even though its version number is lower.
- **Mod managers tab shows installed mods:** the mods in your Titanfall 2 folder and in each r2modman or Thunderstore Mod Manager profile, with version and on/off. Northstar's own mods are hidden unless you tick **Show Northstar's own mods**. Profiles keep Install PartyUp, Launch and Folder.
- **Removed:** the Thunderstore and FlightCore sections of the Mod managers tab.

## 0.2.0-testing.3

- **Launch with Steam** next to **Launch with EA app** on Home, for Steam copies of Titanfall 2. Steam starts the game with `-northstar` itself, so the Steam overlay (Shift+Tab) works and the EA app isn't what starts it. Steam may ask once to allow the launch option. Non-Steam copies keep a single **Launch Game** button.
- The Mod managers tab's profiles get **Launch (Steam)** and **Launch (EA)** the same way.

## 0.2.0-testing.2

- **Updating the manager leaves one copy.** The new version is saved as `PartyUp-Manager-<version>.exe` next to the old one, started, and it deletes the old exe once that has closed (it keeps trying for 20 seconds). A manager that an older version updated in place renames itself to match its version.
- **No more outdated Labs builds.** A Labs build older than the stable release (its feature has already shipped) isn't offered on Versions or Home any more. Labs users with no current playtest get the newest alpha, beta or stable build instead.

## 0.2.0-testing.1

For PartyUp 1.6, where private matches run through the Steam relay.

- **Network tab rewritten.** Check My Network now checks what hosting actually needs since PartyUp 1.6: Steam running, Steam's servers reachable, and Steam's relay network for Titanfall 2. The UPnP, CGNAT, double NAT and IPv6 checks, the UDP 37015 port test and the "Allow hosting through Windows Firewall" button are gone: none of them matter with the relay.
- **Old firewall rule cleanup.** If the UDP 37015 rule from the 1.5 Labs builds is still there, the Network tab offers to remove it.
- **Launch Game** replaces Launch Northstar on Home (it still starts the game through Northstar).
- **New Mod managers tab:**
  - **Thunderstore:** shows the newest approved PartyUp on Thunderstore and installs, updates or repairs it from there. Thunderstore updates wait for moderator approval, so GitHub can be ahead.
  - **r2modman and Thunderstore Mod Manager:** lists your Northstar profiles with the PartyUp version in each. **Install / Update / Repair** puts your channel's build into a profile, **Launch** starts Northstar with that profile (like Start modded), **Folder** opens it.
  - **FlightCore:** finds FlightCore and the Titanfall 2 folder it uses, offers **Use this folder** if it differs from the manager's, and **Open FlightCore**. FlightCore still can't install PartyUp itself, but launches it fine.
- Wording: saved groups are gone from PartyUp, so the manager no longer mentions them.
- Bug reports include the new network check.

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
