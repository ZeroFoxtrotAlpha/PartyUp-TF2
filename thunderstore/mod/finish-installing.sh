#!/bin/sh
# PartyUp: Finish Installing, for Linux.
#
# Mod managers like r2modman only put a package's "mods" folder in your game, and leave its plugin out. Northstar
# looks for plugins in its "packages" folder. So this makes a folder there, with two links in it that lead to the
# "finish" folder next to this file: "plugins" and "bin".
#
# It downloads nothing, copies nothing and doesn't need root. When your mod manager updates PartyUp, turns it off
# or removes it, the links follow: they only ever lead to what's in here.

problem() {
    printf '\n%s\n\n' "$1"
    exit 1
}

here=$(cd "$(dirname "$0")" && pwd) || exit 1
top=$(cd "$here/../.." && pwd) || exit 1
to=$top/packages/zerofoxtrotalpha-PartyUp-@version@
from=../../mods/$(basename "$here")/finish

if [ ! -f "$here/finish/plugins/PartyUp.dll" ] || [ ! -f "$here/finish/bin/PartyUpSteam.exe" ]; then
    problem "Some of PartyUp's files aren't next to this one. Install PartyUp again in your mod manager."
fi

if [ -f "$top/plugins/PartyUp.dll" ]; then
    cmp -s "$top/plugins/PartyUp.dll" "$here/finish/plugins/PartyUp.dll" ||
        problem "Another version of PartyUp's plugin is here: $top/plugins/PartyUp.dll
Delete that file, and run this again."
    printf '\n%s\n\n' "PartyUp is complete already. If the game is open, start it again."
    exit 0
fi

if [ -f "$top/manifest.json" ]; then
    # The whole package is here, unpacked by hand or by the PartyUp Manager.
    to=$top
    from=mods/$(basename "$here")/finish
else
    for old in "$top"/packages/*; do
        case $(basename "$old" | tr '[:upper:]' '[:lower:]') in zerofoxtrotalpha-partyup-*) ;; *) continue ;; esac
        [ -d "$old/mods" ] && problem "There's a complete PartyUp here already, put in by hand or by the PartyUp Manager: $old
That's the one you play with. To use the one from your mod manager, delete that folder, and run this again."
        # A folder this made before only has the two links. This takes them out, and not what they lead to.
        for link in "$old/plugins" "$old/bin"; do
            [ -L "$link" ] && rm "$link"
        done
        rmdir "$old" 2>/dev/null
    done
fi

mkdir -p "$to"
for name in plugins bin; do
    if [ -L "$to/$name" ]; then rm "$to/$name"; else rmdir "$to/$name" 2>/dev/null; fi
    ln -s "$from/$name" "$to/$name" 2>/dev/null
done
if [ ! -f "$to/plugins/PartyUp.dll" ] || [ ! -f "$to/bin/PartyUpSteam.exe" ]; then
    problem "The links couldn't be made in $to. Put PartyUp in by hand instead. The steps are at
https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2#install"
fi
printf '\n%s\n\n' "PartyUp is complete now. Start the game again, and it's all there."
