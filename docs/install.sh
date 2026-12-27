#!/bin/sh
# PartyUp for Linux: Steam Deck, Steam Machine and other PCs with Steam.
#
#   curl -fsSL https://zerofoxtrotalpha.github.io/PartyUp-TF2/install.sh | sh
#
# It gets PartyUp Manager from GitHub, checks it, and puts it in your app menu and in Steam. PartyUp
# Manager then sets up Titanfall 2: GE-Proton, Northstar and PartyUp. Run it again to update or repair.
#
#   ... | sh -s -- --uninstall     takes PartyUp Manager out again. Your game and your mods stay.
#   ... | sh -s -- --yes           doesn't ask before it restarts Steam.
#   ... | sh -s -- --testing       gets the versions for testing. Without it, you're back on the usual ones.
#
# Everything goes in your home folder. It never needs sudo or a password.
# Nothing runs before the last line, so a download that was cut off does nothing.

partyup() {
    set -u
    track=stable
    RELEASES='https://api.github.com/repos/ZeroFoxtrotAlpha/PartyUp-TF2/releases?per_page=100'
    PAGE='https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2/releases'
    TAB=$(printf '\t')

    say() { printf '%s\n' "$*"; }
    stop() {
        printf '\n%s\n' "$*" >&2
        exit 1
    }

    remove='' yes=''
    for option in "$@"; do
        case $option in
            --uninstall) remove=1 ;;
            --yes | -y) yes=--yes ;;
            --testing) track=testing ;;
            *)
                say 'Options: --uninstall, --yes, --testing'
                exit 2
                ;;
        esac
    done

    [ "$(uname -s)" = Linux ] || stop 'This is for Linux. On Windows, download PartyUp-Manager.exe from' "$PAGE"
    [ "$(id -u)" != 0 ] || stop 'Run this as yourself, without sudo. Everything goes in your own home folder.'
    [ -n "${HOME:-}" ] && [ -d "$HOME" ] && [ -w "$HOME" ] || stop "Your home folder can't be written to, so nothing was installed."
    case $(uname -m) in
        x86_64 | amd64) ;;
        *) stop "PartyUp doesn't work on this kind of processor yet, so nothing was changed." ;;
    esac
    file=PartyUp-Manager-x86_64.AppImage

    # Normally the manager is with your other programs. The Steam from Flatpak can only start what's in
    # its own folder. The manager itself says which of the two it has to be.
    case ${XDG_DATA_HOME:-} in
        /*) usual="$XDG_DATA_HOME/PartyUp" ;;
        *) usual="$HOME/.local/share/PartyUp" ;;
    esac
    flatpak="$HOME/.var/app/com.valvesoftware.Steam/PartyUp"

    if [ -n "$remove" ]; then
        code=0 found=''
        for folder in "$usual" "$flatpak"; do
            [ -f "$folder/$file" ] || continue
            found=1
            "$folder/$file" /unsetup $yes || code=$?
            rm -f "$folder/$file" "$folder/$file.new"
            rmdir "$folder" 2> /dev/null
        done
        [ -n "$found" ] || say "PartyUp Manager isn't installed."
        [ -z "$found" ] || say 'PartyUp Manager is gone. Titanfall 2, Northstar and your mods are still there.'
        exit $code
    fi

    if command -v curl > /dev/null 2>&1; then
        # The second one shows how far it is.
        read_page() { curl -fsSL --retry 2 --connect-timeout 20 -H 'Accept: application/vnd.github+json' "$1"; }
        save_file() { curl -fL --progress-bar --retry 2 --connect-timeout 20 -o "$2" "$1"; }
    elif command -v wget > /dev/null 2>&1; then
        read_page() { wget -q -T 20 -t 3 -O - "$1"; }
        save_file() { wget -q -T 20 -t 3 -O "$2" "$1"; }
    else
        stop 'This needs curl or wget. Install one of them with your package manager and try again.'
    fi
    command -v sha256sum > /dev/null 2>&1 || stop "This needs sha256sum, which is in the package coreutils."
    sum_of() { sha256sum < "$1" | cut -d ' ' -f 1; }

    case $track in
        testing) say 'Looking for the newest PartyUp Manager for testing' ;;
        *) say 'Looking for the newest PartyUp Manager' ;;
    esac
    list=$(read_page "$RELEASES") || stop "GitHub didn't answer, so nothing was changed. Check your connection and try again in a few minutes."
    # One line for each text or yes/no in GitHub's answer: name, tab, value. Everything between quotation
    # marks is taken as a whole, so release notes can't look like something else.
    list=$(printf '%s' "$list" | LC_ALL=C awk '
        BEGIN { RS = "\"" }
        inside {
            text = text $0
            slashes = 0
            for (i = length($0); i > 0 && substr($0, i, 1) == "\\"; i--) slashes++
            if (slashes % 2) { text = text "\""; next }
            inside = 0
            if (name != "") { print name "\t" text; name = "" } else last = text
            next
        }
        {
            gsub(/[ \t\r\n]/, "")
            name = ""
            if (substr($0, 1, 1) == ":") {
                if ($0 == ":") name = last
                else if ($0 ~ /^:(true|false)[,}]/) print last "\t" (substr($0, 2, 4) == "true" ? "true" : "false")
            }
            last = ""
            text = ""
            inside = 1
        }')
    # The newest one for everybody: tagged manager-1.2.3, and not one for testing. With --testing, one
    # tagged manager-1.2.3-testing.4 counts, too, until 1.2.3 itself is there.
    new=$(printf '%s\n' "$list" | awk -F '\t' -v want="$file" -v track="$track" '
        function newer(a, b,    x, y, i) {
            sub(/-testing/, "", a) || a = a ".999999"
            sub(/-testing/, "", b) || b = b ".999999"
            split(a, x, "."); split(b, y, ".")
            for (i = 1; i <= 4; i++) if (x[i] + 0 != y[i] + 0) return x[i] + 0 > y[i] + 0
            return 0
        }
        $1 == "tag_name" {
            version = $2
            sub(/^manager-v?/, "", version)
            test = track == "testing" && $2 ~ /^manager-v?[0-9]+\.[0-9]+\.[0-9]+-testing\.[0-9]+$/
            if (!test && $2 !~ /^manager-v?[0-9]+\.[0-9]+\.[0-9]+$/) version = ""
            hidden = 0
        }
        ($1 == "draft" || $1 == "prerelease" && !test) && $2 == "true" { hidden = 1 }
        $1 == "name" { asset = $2; sum = "" }
        $1 == "digest" { sum = $2 }
        $1 == "browser_download_url" && asset == want && version != "" && !hidden && (best == "" || newer(version, best)) { best = version; line = version "\t" sum "\t" $2 }
        END { if (best != "") print line }')
    [ -n "$new" ] || stop "GitHub has no PartyUp Manager for this device yet. Look at $PAGE"
    version=${new%%"$TAB"*}
    rest=${new#*"$TAB"}
    sum=${rest%%"$TAB"*}
    url=${rest#*"$TAB"}
    sum=${sum#sha256:}
    case $url in
        https://github.com/*) ;;
        *) stop "GitHub's answer looks different than expected, so nothing was changed." ;;
    esac
    [ ${#sum} -eq 64 ] || stop "GitHub lists no checksum for PartyUp Manager $version, so it can't be checked and nothing was changed."

    work=$(mktemp -d "$HOME/.partyup-install.XXXXXX") || stop "Couldn't make a folder in your home folder, so nothing was changed. Is the drive full?"
    trap 'rm -rf "$work"' EXIT
    trap 'exit 130' INT TERM HUP
    ready="$work/$file"
    for old in "$usual/$file" "$flatpak/$file"; do
        if [ -f "$old" ] && [ "$(sum_of "$old")" = "$sum" ]; then
            say "PartyUp Manager $version is up to date"
            cp "$old" "$ready" || stop 'Your drive is full, so nothing was changed.'
            break
        fi
    done
    if [ ! -f "$ready" ]; then
        say "Downloading PartyUp Manager $version"
        save_file "$url" "$ready" || stop "The download didn't finish, so nothing was changed. Check your connection and free space, and try again."
        [ "$(sum_of "$ready")" = "$sum" ] || stop "PartyUp Manager didn't arrive the way it was put online, so nothing was changed. Try again later."
    fi
    chmod 755 "$ready"

    place=$("$ready" /where) || stop "PartyUp Manager doesn't start on this Linux, so nothing was changed. The lines above say what's missing."
    folder=$(dirname "$place")
    # First next to where it goes, then in one step, so there's never half a file. One that's open goes on.
    mkdir -p "$folder" && cp "$ready" "$place.new" && chmod 755 "$place.new" && mv -f "$place.new" "$place" || {
        rm -f "$place.new"
        stop "Couldn't put PartyUp Manager in $folder. Is the drive full?"
    }
    for old in "$usual/$file" "$flatpak/$file"; do
        # Steam is another one now than the last time.
        [ "$old" = "$place" ] || rm -f "$old"
    done
    say "PartyUp Manager is in $folder"
    say ''
    rm -rf "$work"

    code=0
    testing=''
    [ "$track" = stable ] || testing=--testing
    "$place" /setup $yes $testing || code=$?
    exit $code
}

{ partyup "$@"; exit; }
