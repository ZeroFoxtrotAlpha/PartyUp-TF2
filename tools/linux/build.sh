#!/bin/bash
# Builds PartyUp Manager for Linux.
#
#   sudo tools/linux/build.sh <where to put it> [test]
#
# "test" runs the unit tests first. PARTYUP_STORE=Flathub builds one that leaves updates to that store.
#
# It builds in the small Ubuntu 20.04 that prepare.sh makes, with your own Rust (rustup), so the result
# runs on everything newer. The AppImage is the program itself with its icon and menu entry behind it.
# That way it doesn't need FUSE, and it starts as fast as a normal program.
set -euo pipefail
[ "$(id -u)" = 0 ] || { echo "This has to run as root, because it builds in a chroot."; exit 1; }
out=$1
shift
repo=$(cd "$(dirname "$0")/../.." && pwd)
user=${SUDO_USER:-${BUILD_USER:?Say whose Rust to use: BUILD_USER=name}}
home=$(getent passwd "$user" | cut -d: -f6)
root=${PARTYUP_ROOT:-/opt/partyup-build/focal}
base=${PARTYUP_WORK:-$home/.cache/partyup-build}
arch=x86_64 tests=''
for a in "$@"; do
  case $a in
    test) tests=1 ;;
    "$arch") ;;
    *) echo "Unknown: $a"; exit 2 ;;
  esac
done
[ -e "$root/ready" ] || { echo "Run tools/linux/prepare.sh $root first."; exit 1; }

# The source is copied, because building on a shared Windows drive is several times slower.
runuser -u "$user" -- mkdir -p "$base/source" "$base/target"
runuser -u "$user" -- rsync -a --delete --exclude target --exclude .git --exclude testkit --exclude '*.zip' "$repo/" "$base/source/"
clean() { for m in "$home/.rustup" "$home/.cargo" "$base" /proc /dev; do umount -q "$root$m" 2> /dev/null || true; done; }
trap clean EXIT
clean
for m in "$home/.rustup" "$home/.cargo" "$base" /proc /dev; do
  mkdir -p "$root$m"
  mount --bind "$m" "$root$m"
done
id=$(id -u "$user"):$(id -g "$user")
inside() {
  # Without the home folder's path, and the user name in it, inside the program.
  chroot --userspec="$id" "$root" /usr/bin/env -i HOME="$home" PATH="$home/.cargo/bin:/usr/bin:/bin" LANG=C.UTF-8 CARGO_TERM_COLOR=never TMPDIR="$base/tmp" \
    CARGO_TARGET_DIR="$base/target" RUSTFLAGS="--remap-path-prefix=$home=home" CFLAGS="-ffile-prefix-map=$home=home" ${PARTYUP_STORE:+PARTYUP_STORE="$PARTYUP_STORE"} ${OFFLINE:+CARGO_NET_OFFLINE=true} "$@"
}
runuser -u "$user" -- mkdir -p "$base/tmp"
cp /etc/resolv.conf "$root/etc/resolv.conf"

mkdir -p "$out"
target=$arch-unknown-linux-gnu
runuser -u "$user" -- "$home/.cargo/bin/rustup" -q target add "$target"
for what in ${tests:+test} build; do
  inside PKG_CONFIG_PATH="/usr/lib/$arch-linux-gnu/pkgconfig" bash -c "cd '$base/source/installer' && cargo $what --release --locked --target $target"
done

work=$(mktemp -d)
app="$work/PartyUp-Manager-$arch.AppImage"
cp "$base/target/$target/release/PartyUp-Manager" "$app"
dir=$work/dir
name=io.github.zerofoxtrotalpha.PartyUpManager
mkdir "$dir"
cp "$repo/package/icon.png" "$dir/$name.png"
cp "$repo/package/icon.png" "$dir/.DirIcon"
printf '[Desktop Entry]\nType=Application\nName=PartyUp Manager\nGenericName=Mod Manager\nComment=Play Northstar with friends\nExec=PartyUp-Manager\nIcon=%s\nTerminal=false\nCategories=Game;\nKeywords=Northstar;mods;servers;party;\nStartupWMClass=%s\n' $name $name > "$dir/$name.desktop"
printf '#!/bin/sh\nexec "${APPIMAGE:?}" "$@"\n' > "$dir/AppRun"
chmod 755 "$dir/AppRun"
# The three letters that say it's an AppImage of the second kind.
printf 'AI\002' | dd of="$app" bs=1 seek=8 conv=notrunc status=none
# Everything behind the program's own last table is the pack. Tools look for it exactly there.
python3 - "$app" << 'EOF'
import struct, sys
with open(sys.argv[1], 'r+b') as f:
    head = f.read(64)
    end = struct.unpack('<Q', head[40:48])[0] + struct.unpack('<H', head[58:60])[0] * struct.unpack('<H', head[60:62])[0]
    size = f.seek(0, 2)
    assert end == size, f'the program ends at {end}, and its file at {size}'
EOF
mksquashfs "$dir" "$work/pack" -quiet -no-progress -all-root -noappend -comp gzip -mkfs-time 0 -all-time 0
cat "$work/pack" >> "$app"
chmod 755 "$app"
if grep -q -a -F "$home/" "$app"; then echo "$app has your home folder in it."; exit 1; fi
cp "$app" "$out/"
rm -rf "$work"
ls -l "$out/$(basename "$app")"
