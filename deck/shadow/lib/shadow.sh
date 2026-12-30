#!/usr/bin/env bash
# One binary and one working profile for all four Play modes.
set -euo pipefail
umask 077
mode=$1
method=$2
shift 2
root=$(cd -- "$(dirname -- "$0")/.." && pwd -P)
scale=${1:-3}
bin="$root/lib/piney-game"
builder="$root/lib/piney-build"
game=${PINEY_GAME_DIR:-"$root/../../../piney-apples-data/game"}
data=${XDG_DATA_HOME:-"$HOME/.local/share"}
store="$data/piney-deck-clock"
profile="$store/shadow-profile"
cache="$store/game-v37"
preview="$data/piney-deck-preview"
if [[ -d "$store/profile/memcard/slot1" ]]; then preview="$store/profile"; fi
if [[ -d "$store/cache-profile/memcard/slot1" ]]; then preview="$store/cache-profile"; fi
if [[ -d "$store/pivot-profile/memcard/slot1" ]]; then preview="$store/pivot-profile"; fi
cd -- "$root"
message() {
    printf '%s\n' "$1" >&2
    if [[ -n "${DISPLAY:-}${WAYLAND_DISPLAY:-}" && -z "${PINEY_NO_DIALOG:-}" ]]; then
        if command -v kdialog >/dev/null; then
            kdialog --title 'Piney Deck • Shadow' --msgbox "$1" || :
        elif command -v zenity >/dev/null; then
            zenity --info --no-markup --title='Piney Deck • Shadow' --text="$1" || :
        fi
    fi
}
fail() { message "$1"; exit 1; }
executable() {
    [[ -f "$1" ]] || fail "Missing lib/${1##*/}. Build the two programs as described in deck/shadow/README.md."
    if [[ ! -x "$1" ]]; then
        chmod u+x -- "$1" 2>/dev/null || :
        [[ -x "$1" ]] || fail "Cannot execute lib/${1##*/}. Use a writable Linux checkout under Home and retry."
    fi
}
ready() {
    [[ -r "$1/infection.disc" && -r "$1/chunks.pak" && -r "$1/stamp.txt" ]] &&
        grep -Eq '^data = 37[[:space:]]*$' "$1/stamp.txt" &&
        grep -Eq '^pack = 2[[:space:]]*$' "$1/stamp.txt"
}
case "$scale" in 1|2|3) ;; *) fail "Run with no argument for 3x, or choose 1, 2 or 3.";; esac
executable "$bin"
unset PINEY_REDRAW_CSV PINEY_LOAD_CSV PINEY_DECK_CACHE_MIB
mkdir -p "$root/private" "$root/results"
private=$(mktemp -d "$root/private/$(date +%Y%m%d-%H%M%S)-$mode-$method-XXXXXX")
log="$private/local.log"
if [[ "$mode" == check ]]; then
    export PINEY_HOME="$private/test-home"
    "$bin" --probe-check "$private/report" --render-scale "$scale" >"$log" 2>&1 || fail "Graphics check failed. See $log."
    cat "$private/report/summary.txt"
    exit 0
fi
mkdir -p "$store"
exec 9>"$store/running.lock"
flock -n 9 || fail "Another Clock, Cache, Pivot or Shadow session or data build is open. Close it first."
stage=''
cleanup() {
    if [[ -n "$stage" && "$stage" == "$store"/.stage-* && -d "$stage" ]]; then rm -rf -- "$stage"; fi
}
trap cleanup EXIT
if ready "$cache"; then
    game="$cache"
elif ! ready "$game"; then
    [[ ! -e "$cache" && ! -L "$cache" ]] || fail "Incomplete Clock cache at $cache. Move it aside before retrying. Your original install is untouched."
    [[ -r "$game/infection.disc" && -r "$game/chunks.pak" ]] || fail "Place the repository beside piney-apples-data or set PINEY_GAME_DIR to the folder containing infection.disc and chunks.pak."
    executable "$builder"
    stage=$(mktemp -d "$store/.stage-XXXXXX")
    printf 'First launch only. Building and verifying a separate Infection copy. This can take several minutes.\n'
    if ! "$builder" --out "$stage" "$game/infection.disc" 2>&1 | tee "$private/builder.log"; then
        fail "Could not prepare version 37. Check free space and $private/builder.log. The original files have not been changed."
    fi
    ready "$stage" || fail "Builder did not produce a complete version 37 copy. See $private/builder.log."
    mv -nT -- "$stage" "$cache"
    [[ ! -e "$stage" ]] || fail "Clock data already exists. Close any other session and try again."
    stage=''
    game="$cache"
fi
args=(--game "$game" --volume 1 --renderer modern --render-scale "$scale" --deck-rate 60 --fps-cap 0 --deck-fifo --deck-original-detail --fullscreen --deck-direct --deck-camera --deck-paced --deck-snow)
export PINEY_DECK_CACHE_MIB=1024
# Keep the camera, cache, render scale and scheduler identical across the four
# comparisons. The standalone Pivot kit had its own profile. This folder
# shares the Shadow copy, so all four launchers can use the same save.
case "$method" in
    shadow) args+=(--deck-pivot --deck-shadows --deck-models) ;;
    pivot) args+=(--deck-pivot) ;;
    models) args+=(--deck-pivot --deck-models) ;;
    shadows) args+=(--deck-pivot --deck-shadows) ;;
    *) fail "Unknown camera test." ;;
esac
args+=(--deck-steady --deck-motion)
case "$mode" in
    trial)
        export PINEY_HOME="$private/test-home"
        mkdir "$PINEY_HOME"
        printf 'rewind = false\nfast_forward_button = "none"\n' > "$PINEY_HOME/settings.toml"
        args+=(--mode world:0 --no-events --no-card)
        ;;
    play)
        if [[ ! -e "$profile" && ! -L "$profile" ]]; then
            stage=$(mktemp -d "$store/.stage-XXXXXX")
            card="$preview/memcard/slot1"
            [[ -d "$card" && -r "$card" && -x "$card" ]] || fail "No readable Pivot, Cache, Clock or Preview card at $card. TryShadow.sh runs without a save. The original profile has not changed."
            link=$(find -H "$card" -type l -print -quit) || fail "Could not inspect the existing card."
            [[ -z "$link" ]] || fail "Card contains symbolic links. Stopping before copying."
            mkdir "$stage/memcard"
            cp -R -- "$card/." "$stage/memcard/slot1" || fail "Unable to copy the source card. No original files were changed."
            if [[ -f "$preview/settings.toml" ]]; then
                cp -- "$preview/settings.toml" "$stage/settings.toml"
            else
                printf 'rewind = false\n' > "$stage/settings.toml"
            fi
            mv -nT -- "$stage" "$profile"
            [[ ! -e "$stage" ]] || fail "A Shadow profile already exists. No progress was replaced."
            stage=''
        fi
        [[ -d "$profile/memcard/slot1" && ! -L "$profile" && ! -L "$profile/memcard" && ! -L "$profile/memcard/slot1" ]] || fail "Inspect the existing profile at $profile. It was not replaced."
        export PINEY_HOME="$profile"
        args+=(--mode game --card "$profile/memcard/slot1" --trace-field)
        ;;
    *) fail "Unknown shortcut." ;;
esac
run="$root/results/${private##*/}"
mkdir "$run"
export PINEY_REDRAW_CSV="$run/redraw.csv" PINEY_LOAD_CSV="$run/load.csv"
printf 'Piney Deck Shadow • %s at %sx. Results in %s\n' "$method" "$scale" "$run"
if [[ "$mode" == play ]]; then
    note='See a hitch? Double-tap fast-forward, then continue at normal speed. Logging covers the first six minutes in game.'
    if [[ -t 1 ]]; then
        printf '\n%s\n\n' "$note"
        sleep 2
    else
        message "$note"
    fi
fi
if ! "$bin" "${args[@]}" >"$log" 2>&1; then
    tail -10 "$log" >&2
    fail "Game stopped. Check $log. Your original installation and earlier cards are separate."
fi
[[ -s "$run/redraw.csv" ]] || fail "No trace. Check $log."
export LC_ALL=C
# A source checkout can be newer than the packaged trial. Ask the program
# for its own revision instead of hard-coding the original archive ID.
build_id=$("$bin" --version 2>&1 | awk '/piney-game build/ {print $NF; exit}') || build_id=unknown
build_id=${build_id:-unknown}
awk -f "$root/lib/timeline.awk" "$run/redraw.csv" > "$run/timeline.csv"
{
    awk -v method="$method" -v target=60 -v scale="$scale" -v poses=smooth -v mode="$mode" -f "$root/lib/field-summary.awk" "$run/redraw.csv"
    awk -f "$root/lib/handoff.awk" "$run/redraw.csv"
    if [[ -s "$run/load.csv" ]]; then awk -f "$root/lib/load.awk" "$run/load.csv"; fi
    awk -f "$root/lib/clock.awk" "$run/redraw.csv"
    awk -f "$root/lib/cache.awk" "$run/redraw.csv"
    awk -v events="$run/camera.csv" -f "$root/lib/pivot.awk" "$run/redraw.csv"
    awk -v marks="$run/markers.csv" -v windows="$run/before-taps.csv" -f "$root/lib/shadow.awk" "$run/redraw.csv"
    printf 'Build %s. Extra runtime texture budget %s MiB.\n' "$build_id" "$PINEY_DECK_CACHE_MIB"
} > "$run/summary.txt"
cat "$run/summary.txt"
