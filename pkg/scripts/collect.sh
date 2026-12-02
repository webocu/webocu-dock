#!/bin/sh
# WebOCU Dock: the root helper. The app runs in a jail where listApps is refused and other
# apps' folders are out of sight, so it asks the Homebrew Channel to run this as root:
#
#   sh collect.sh list                     listApps -> <app>/cache/apps.json, the inputs -> inputs.json;
#                                          prints "ok <bytes>"
#   sh collect.sh home on|off              the remote's HOME opens this app, or LG Home again
#   sh collect.sh icons <id> <png> ...     copies each icon to <app>/cache/icons/<id>.png when it is
#                                          new or changed; prints "ok <copied> of <n>"
#
# list and icons write into the app's own folder only (cache/, removed with the app). home writes the
# Input Hook's settings file and runs webocu-dock's key engine (homehook/homehook.sh, see its header):
# a copy of it in the app's data folder, linked from /var/lib/webosbrew/init.d so it starts at boot.
# Plain busybox sh.

APP_DIR=$(cd "$(dirname "$0")/.." && pwd)
APP_ID=$(basename "$APP_DIR")
CACHE=$APP_DIR/cache

fail() { echo "error $*"; exit 1; }

case "${1:-}" in
list)
    mkdir -p "$CACHE" || fail "mkdir $CACHE"
    tmp=$CACHE/apps.json.new
    for uri in luna://com.webos.service.applicationmanager/listApps luna://com.webos.applicationManager/listApps; do
        luna-send -n 1 "$uri" '{}' </dev/null >"$tmp" 2>/dev/null
        if grep -q '"returnValue": *true' "$tmp" 2>/dev/null; then
            chmod 644 "$tmp"
            mv -f "$tmp" "$CACHE/apps.json" || fail "mv"
            # The TV's inputs (HDMI...), which the app may not ask for itself.
            luna-send -n 1 luna://com.webos.service.eim/getAllInputStatus '{}' </dev/null >"$CACHE/inputs.json.new" 2>/dev/null &&
                chmod 644 "$CACHE/inputs.json.new" && mv -f "$CACHE/inputs.json.new" "$CACHE/inputs.json"
            echo "ok $(wc -c <"$CACHE/apps.json")"
            exit 0
        fi
    done
    rm -f "$tmp"
    fail "listApps gave no list"
    ;;
home)
    on=${2:-}
    data=/media/developer/apps/var/lib/webocu/$APP_ID
    keys=/home/root/.config/lginputhook/keybinds.json
    engine=$data/homehook.sh
    command -v node >/dev/null 2>&1 || fail "no node to edit $keys"
    mkdir -p "$(dirname "$keys")" "$data" || fail "mkdir"
    [ -f "$keys" ] || echo '{}' >"$keys"
    # Key 773 is the Magic Remote's HOME. Edited in place: Input Hook watches the file.
    node -e 'var fs=require("fs"),f=process.argv[1],id=process.argv[2],on=process.argv[3]==="on",o={};
        try{o=JSON.parse(fs.readFileSync(f,"utf8"))}catch(e){}
        var b=o["773"];if(on)o["773"]={action:"launch",id:id};else if(b&&b.action==="launch"&&b.id===id)delete o["773"];
        fs.writeFileSync(f,JSON.stringify(o))' "$keys" "$APP_ID" "$on" || fail "keybinds"
    if [ "$on" = on ]; then
        cp "$APP_DIR/homehook/homehook.sh" "$engine.new" && chmod 755 "$engine.new" && mv -f "$engine.new" "$engine" || fail "engine"
        LAUNCHER_ID=$APP_ID sh "$engine" start | tr '\n' ' '
        LAUNCHER_ID=$APP_ID sh "$engine" enable | tr '\n' ' '
    elif [ -f "$engine" ]; then
        LAUNCHER_ID=$APP_ID sh "$engine" disable | tr '\n' ' '
    fi
    echo "ok home $on"
    ;;
icons)
    shift
    mkdir -p "$CACHE/icons" || fail "mkdir icons"
    chmod 755 "$CACHE" "$CACHE/icons"
    n=0
    copied=0
    while [ $# -ge 2 ]; do
        id=$1
        src=$2
        shift 2
        case "$id" in "" | *[!A-Za-z0-9._-]*) continue ;; esac
        case "$src" in /*.png | /*.PNG) ;; *) continue ;; esac
        n=$((n + 1))
        dst=$CACHE/icons/$id.png
        [ -f "$src" ] || continue
        if [ ! -f "$dst" ] || [ "$src" -nt "$dst" ] || ! cmp -s "$src" "$dst"; then
            cp -f "$src" "$dst.new" && chmod 644 "$dst.new" && mv -f "$dst.new" "$dst" && copied=$((copied + 1))
        fi
    done
    echo "ok $copied of $n"
    ;;
*)
    fail "usage: collect.sh list | home on|off | icons <id> <png> ..."
    ;;
esac
