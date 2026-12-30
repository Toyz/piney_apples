#!/usr/bin/env bash
# One binary and one working profile for both Play modes.
set -euo pipefail
umask 077
mode=$1
method=$2
shift 2
root=$(cd -- "$(dirname -- "$0")/.." && pwd -P)
scale=3
logging=yes
shape=4:3
water=both
hud=on
gate=on
field=on
bubbles=on
shadow=2
owners=on
smoke=on
export PINEY_EMBER_FINE_SHADOWS=0
for option in "$@"; do
    case "${option,,}" in
        1|2|3) scale=$option ;;
        nolog) logging=no ;;
        wide) shape=wide ;;
        fineshadows) shadow=2 ;;
        shadows[1-4]x) shadow=${option:7:1} ;;
        nohud) hud=off ;;
        nogate) gate=off ;;
        nofieldfx) field=off ;;
        stockbubbles) bubbles=off ;;
        smokeonly) owners=off ;;
        ownersonly) smoke=off ;;
        timeonly) water=timing ;;
        fineonly) water=resolution ;;
        stockwater) water=stock ;;
        *) printf 'See START-HERE.txt for valid switches. Example: bash PlayBeacon.sh Wide NoLog\n' >&2; exit 2 ;;
    esac
done
export PINEY_SHADOW_SCALE="$shadow"
bin="$root/lib/piney-game"
builder="$root/lib/piney-build"
game=${PINEY_GAME_DIR:-"$root/../piney-apples-data/game"}
if [[ -z ${PINEY_GAME_DIR:-} && ! -d "$game" && -f "$root/../../Cargo.toml" ]]; then
    game="$root/../../../piney-apples-data/game"
fi
data=${XDG_DATA_HOME:-"$HOME/.local/share"}
store="$data/piney-deck-clock"
profile="$store/stride-profile"
legacy="$store/game-v37"
preview="$data/piney-deck-preview"
if [[ -d "$store/profile/memcard/slot1" ]]; then preview="$store/profile"; fi
if [[ -d "$store/cache-profile/memcard/slot1" ]]; then preview="$store/cache-profile"; fi
if [[ -d "$store/pivot-profile/memcard/slot1" ]]; then preview="$store/pivot-profile"; fi
if [[ -d "$store/shadow-profile/memcard/slot1" ]]; then preview="$store/shadow-profile"; fi
if [[ -d "$store/scenery-profile/memcard/slot1" ]]; then preview="$store/scenery-profile"; fi
kit=Beacon
release='Beacon 1'
for older in stride return orbit anchor ripple journal prism ember; do
    if [[ -d "$store/$older-profile/memcard/slot1" ]]; then preview="$store/$older-profile"; fi
done
profile="$store/beacon-profile"
cd -- "$root"
message() {
    printf '%s\n' "$1" >&2
    if [[ -n "${DISPLAY:-}${WAYLAND_DISPLAY:-}" && -z "${PINEY_NO_DIALOG:-}" ]]; then
        if command -v kdialog >/dev/null; then
            kdialog --title 'Piney Deck • Beacon' --msgbox "$1" || :
        elif command -v zenity >/dev/null; then
            zenity --info --no-markup --title='Piney Deck • Beacon' --text="$1" || :
        fi
    fi
}
fail() { message "$1"; exit 1; }
executable() {
    [[ -f "$1" ]] || fail "Missing lib/${1##*/}. Extract the complete Beacon archive into a new folder."
    if [[ ! -x "$1" ]]; then
        chmod u+x -- "$1" 2>/dev/null || :
        [[ -x "$1" ]] || fail "Cannot execute lib/${1##*/}. Extract the full kit to a writable Linux folder under Home and retry."
    fi
}
ready() {
    [[ -r "$1/infection.disc" && -r "$1/chunks.pak" && -r "$1/stamp.txt" ]] &&
        grep -Eq '^data = 37[[:space:]]*$' "$1/stamp.txt" &&
        grep -Eq '^pack = 2[[:space:]]*$' "$1/stamp.txt"
}
case "$scale" in 1|2|3) ;; *) fail "Run with no argument for 3x, or choose 1, 2 or 3.";; esac
executable "$bin"
unset PINEY_REDRAW_CSV PINEY_LOAD_CSV PINEY_DECK_CACHE_MIB PINEY_ORBIT_TRACE
mkdir -p "$root/private"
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
flock -n 9 || fail "Another Deck session or data build is open. Close it first."
stage=''
cleanup() {
    if [[ -n "$stage" && "$stage" == "$store"/.stage-* && -d "$stage" ]]; then rm -rf -- "$stage"; fi
}
trap cleanup EXIT
# Two incompatible stream table layouts both report data 37 / pack 2.
# A cache belongs to the generator that wrote it. Earlier data may supply
# the original disc files but must pass through this builder before play.
executable "$builder"
builder_id=$(sha256sum < "$builder") || fail "Could not identify piney-build."
builder_id=${builder_id%% *}
[[ "$builder_id" =~ ^[0-9a-f]{64}$ ]] || fail "Unexpected builder identifier."
cache="$store/stride-v37-$builder_id"
source_ok() {
    [[ -f "$1/infection.disc" && -r "$1/infection.disc" && -f "$1/chunks.pak" && -r "$1/chunks.pak" ]]
}
if ready "$cache"; then
    game="$cache"
else
    [[ ! -e "$cache" && ! -L "$cache" ]] || fail "Incomplete Deck data at $cache. No files were replaced."
    if [[ -z ${PINEY_GAME_DIR:-} ]] && source_ok "$legacy"; then
        game="$legacy"
    fi
    # Return 1 also kept a builder-specific copy. It is a source only.
    if [[ -z ${PINEY_GAME_DIR:-} ]] && ! source_ok "$game"; then
        for prior in "$store"/stride-v37-*; do
            if ready "$prior" && source_ok "$prior"; then game=$prior; break; fi
        done
    fi
    source_ok "$game" || fail "No readable Infection source. Set PINEY_GAME_DIR to the folder containing infection.disc and chunks.pak."
    stage=$(mktemp -d "$store/.stage-XXXXXX")
    printf 'First launch only. Rebuilding and verifying a separate game data copy from your Infection data. This can take several minutes.\n'
    if ! "$builder" --out "$stage" "$game/infection.disc" 2>&1 | tee "$private/builder.log"; then
        fail "Could not prepare version 37. Check free space and $private/builder.log. The original files have not been changed."
    fi
    ready "$stage" || fail "Builder did not produce a complete version 37 copy. See $private/builder.log."
    mv -nT -- "$stage" "$cache"
    [[ ! -e "$stage" ]] || fail "Deck data already exists. Close any other session and try again."
    stage=''
    game="$cache"
fi
args=(--game "$game" --volume 1 --renderer modern --render-scale "$scale" --deck-rate 60 --fps-cap 0 --deck-fifo --deck-original-detail --fullscreen --deck-direct --deck-camera --deck-paced --deck-snow)
export PINEY_DECK_CACHE_MIB=1024
args+=(--deck-pivot --deck-shadows --deck-models --deck-stride --deck-return --picture-shape "$shape" --deck-town --deck-glow --deck-steady --deck-motion)
args+=(--deck-anchor --deck-ripple --deck-journal)
args+=(--deck-prism)
case "$method" in
    beacon) ;;
    compare) hud=off; gate=off; field=off ;;
    vanilla)
        # Keep the same local data and card, with no Deck timing or UI flags.
        args=(--game "$game" --volume 1 --renderer modern --render-scale "$scale" --fullscreen)
        unset PINEY_DECK_CACHE_MIB PINEY_EMBER_FINE_SHADOWS PINEY_SHADOW_SCALE
        logging=no ;;
    *) fail "Unknown test." ;;
esac
if [[ "$method" != vanilla ]]; then
    if [[ $owners == on ]]; then args+=(--deck-owners); fi
    if [[ $smoke == on ]]; then args+=(--deck-ember); fi
    if [[ $hud == on ]]; then args+=(--deck-hud); fi
    if [[ $gate == on ]]; then args+=(--deck-gate); fi
    if [[ $field == on ]]; then args+=(--deck-field-fx); fi
    if [[ $bubbles == off ]]; then args+=(--deck-no-bubbles); fi
    if [[ $water == both || $water == timing ]]; then args+=(--deck-water-time); fi
    if [[ $water == both || $water == resolution ]]; then args+=(--deck-water-fine); fi
fi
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
            [[ -d "$card" && -r "$card" && -x "$card" ]] || fail "No readable earlier Deck memory card at $card. The original profile has not changed."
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
            [[ ! -e "$stage" ]] || fail "A $kit profile already exists. No progress was replaced."
            stage=''
        fi
        [[ -d "$profile/memcard/slot1" && ! -L "$profile" && ! -L "$profile/memcard" && ! -L "$profile/memcard/slot1" ]] || fail "Inspect the existing profile at $profile. It was not replaced."
        export PINEY_HOME="$profile"
        args+=(--mode game --card "$profile/memcard/slot1")
        if [[ $logging == yes ]]; then args+=(--trace-field); fi
        ;;
    *) fail "Unknown shortcut." ;;
esac
if [[ $logging == no ]]; then
    printf 'Piney Deck %s • %s at %sx. Performance recording is off.\n' "$kit" "$method" "$scale"
    exec "$bin" "${args[@]}"
fi
run="$root/results/${private##*/}"
mkdir -p "$run"
export PINEY_REDRAW_CSV="$run/redraw.csv" PINEY_LOAD_CSV="$run/load.csv"
if [[ $kit == Beacon ]]; then export PINEY_ORBIT_TRACE=1; fi
printf 'Piney Deck %s • %s at %sx. Results in %s\n' "$kit" "$method" "$scale" "$run"
if [[ "$mode" == play ]]; then
    note="15-minute capture. Double-tap fast-forward AFTER a hitch. Quit normally. Add NoLog to skip tracing."
    if [[ $method == beacon ]]; then
        note="Start + Select opens the journal. B closes it. Water $water. $note"
    else
        note="Control uses Ember motion with combined water and enhanced shadows by default. Start + Select opens history. $note"
    fi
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
awk -f "$root/lib/timeline.awk" "$run/redraw.csv" > "$run/timeline.csv"
{
    awk -v method="$method" -v target=60 -v scale="$scale" -v poses=smooth -v mode="$mode" -f "$root/lib/field-summary.awk" "$run/redraw.csv"
    awk -f "$root/lib/handoff.awk" "$run/redraw.csv"
    awk -f "$root/lib/cadence.awk" "$run/redraw.csv"
    if [[ -s "$run/load.csv" ]]; then awk -f "$root/lib/load.awk" "$run/load.csv"; fi
    awk -f "$root/lib/clock.awk" "$run/redraw.csv"
    awk -f "$root/lib/cache.awk" "$run/redraw.csv"
    awk -v events="$run/camera.csv" -f "$root/lib/pivot.awk" "$run/redraw.csv"
    awk -v marks="$run/markers.csv" -v windows="$run/before-taps.csv" -f "$root/lib/shadow.awk" "$run/redraw.csv"
    awk -v lamps="$run/lights.csv" -v turns="$run/turns.csv" -f "$root/lib/scenery.awk" "$run/redraw.csv"
    awk -v data="$run/stride.csv" -f "$root/lib/stride.awk" "$run/redraw.csv"
    if [[ $kit == Return || $kit == Beacon ]]; then
        awk -v data="$run/terrain.csv" -f "$root/lib/terrain.awk" "$run/redraw.csv"
    fi
    if [[ $kit == Beacon ]]; then
        printf 'Owner matching %s. Smoke and clouds %s. Shadow scale %sx. HUD %s. Gate %s. Field FX %s. Bubble motion %s.\n' "$owners" "$smoke" "$shadow" "$hud" "$gate" "$field" "$bubbles"
        printf 'Picture shape %s. Water %s. Capture limit 15 minutes.\n' "$shape" "$water"
        awk -v data="$run/beacon.csv" -f "$root/lib/beacon.awk" "$run/redraw.csv"
        awk -v data="$run/effects.csv" -f "$root/lib/ember.awk" "$run/redraw.csv"
        awk -f "$root/lib/focus.awk" "$run/markers.csv" "$run/effects.csv" > "$run/focus.csv"
        awk -v data="$run/movement.csv" -f "$root/lib/orbit.awk" "$run/redraw.csv"
    fi
    printf 'Build %s. Extra runtime texture budget %s MiB.\n' "$release (Toyz 2d55a49 + Deck changes)" "$PINEY_DECK_CACHE_MIB"
} > "$run/summary.txt"
cat "$run/summary.txt"

# Package just this run once the writer and all summaries are finished.
# A failed compressor never costs the raw CSVs or changes the exit path.
archive="$root/${run##*/}.zip"
if command -v zip >/dev/null && command -v unzip >/dev/null &&
    (cd "$root" && zip -q "$private/capture.zip" "results/${run##*/}/"*.csv "results/${run##*/}/summary.txt") &&
    unzip -tqq "$private/capture.zip" && mv -nT "$private/capture.zip" "$archive" && [[ ! -e "$private/capture.zip" ]]; then
    printf 'Verified results ZIP ready to share in %s\n' "$archive"
else
    printf 'Please zip only this results folder after exit. %s\n' "$run"
fi
