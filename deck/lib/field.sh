#!/usr/bin/env bash
# Field shortcuts share the same build. Only the snow shortcuts enable --deck-snow.
set -euo pipefail
umask 077
mode=$1
method=$2
rate=60
shift 2
root=$(cd -- "$(dirname -- "$0")/.." && pwd -P)
cd -- "$root"
bin="$root/lib/piney-game"
game=${PINEY_GAME_DIR:-"$root/../piney-apples-data/game"}
scale=${1:-3}
poses=${2:-smooth}
message() {
    printf '%s\n' "$1" >&2
    if [[ -n "${DISPLAY:-}${WAYLAND_DISPLAY:-}" && -z "${PINEY_NO_DIALOG:-}" ]]; then
        if command -v kdialog >/dev/null; then
            kdialog --title 'Piney Deck • Field' --msgbox "$1" || :
        elif command -v zenity >/dev/null; then
            zenity --info --no-markup --title='Piney Deck • Field' --text="$1" || :
        fi
    fi
}
fail() {
    message "$1"
    exit 1
}
case "$scale" in
    1|2|3) ;;
    *) fail "Choose a scale from 1 to 3, or run with no arguments for 3×." ;;
esac
case "$poses" in
    smooth|exact) ;;
    *) fail "The optional second argument is smooth or exact." ;;
esac
[[ -x "$bin" ]] || fail "Build and install deck/lib/piney-game first. See DECK.md in the project root."
if [[ "$mode" != check && ( ! -r "$game/infection.disc" || ! -r "$game/chunks.pak" ) ]]; then
    fail "Can't find Infection. Set PINEY_GAME_DIR to the folder with infection.disc and chunks.pak. See START-HERE.txt."
fi
mkdir -p "$root/results" "$root/private"
run=$(mktemp -d "$root/results/$(date +%Y%m%d-%H%M%S)-$mode$rate-$method-${scale}x-$poses-XXXXXX")
private="$root/private/${run##*/}"
mkdir "$private"
unset PINEY_REDRAW_CSV PINEY_LOAD_CSV
export PINEY_HOME="$private/test-home"
args=()
case "$mode" in
    play|trial)
        args=(--game "$game" --volume 1 --renderer modern --deck-rate "$rate" --fps-cap 0 --deck-fifo --deck-original-detail --fullscreen)
        export PINEY_LOAD_CSV="$run/load.csv"
        case "$method" in
            paced|external) args+=(--deck-direct --deck-camera --deck-paced) ;;
            snow) args+=(--deck-direct --deck-camera --deck-paced --deck-snow) ;;
            camera) args+=(--deck-direct --deck-camera) ;;
            *) fail "Unknown timing mode." ;;
        esac
        if [[ "$poses" == exact ]]; then
            args+=(--deck-exact)
        fi
        if [[ "$mode" == trial ]]; then
            mkdir "$PINEY_HOME"
            printf 'rewind = false\nfast_forward_button = "none"\n' > "$PINEY_HOME/settings.toml"
            export PINEY_REDRAW_CSV="$run/redraw.csv"
            args+=(--mode world:0 --no-events --no-card)
        else
            export PINEY_HOME="${XDG_DATA_HOME:-$HOME/.local/share}/piney-deck-preview"
            if [[ "$method" == external ]]; then
                export PINEY_HOME="${XDG_DATA_HOME:-$HOME/.local/share}/piney-deck-import"
                [[ -d "$PINEY_HOME/memcard/slot1" ]] || fail "Use PlayFromCard.sh to import first."
            fi
            mkdir -p "$PINEY_HOME"
            if [[ "$method" == snow && -d "$PINEY_HOME/memcard/slot1" && ! -e "$PINEY_HOME/before-snow" ]]; then
                tmp=$(mktemp -d "$PINEY_HOME/.snow-backup-XXXXXX")
                cp -a -- "$PINEY_HOME/memcard/slot1" "$tmp/slot1" || fail "Card backup failed. Snow did not start."
                mv -nT -- "$tmp" "$PINEY_HOME/before-snow"
                [[ -d "$PINEY_HOME/before-snow/slot1" ]] || fail "Check the before-snow backup."
            fi
            if [[ ! -e "$PINEY_HOME/settings.toml" ]]; then
                (set -C; printf 'rewind = false\n' >"$PINEY_HOME/settings.toml") || fail "Could not create the separate settings file."
            fi
            args+=(--mode game --card "$PINEY_HOME/memcard/slot1" --trace-field)
            export PINEY_REDRAW_CSV="$run/redraw.csv"
        fi
        ;;
    check) args=(--probe-check "$run/report");;
    *) fail "Unknown shortcut.";;
esac
printf 'Piney Deck Field   %s   %s   %sx\nOutput in %s\n' "$mode" "$rate" "$scale" "$run"
if ! "$bin" "${args[@]}" --render-scale "$scale" > "$private/local.log" 2>&1; then
    tail -12 "$private/local.log" >&2
    fail "The game stopped. See $private/local.log. The original launcher remains separate."
fi
if [[ "$mode" == trial || "$mode" == play ]]; then
    [[ -s "$run/redraw.csv" ]] || fail "No timing trace was recorded. See $private/local.log."
    LC_ALL=C awk -v method="$method" -v target="$rate" -v scale="$scale" -v poses="$poses" -v mode="$mode" -f "$root/lib/field-summary.awk" "$run/redraw.csv" > "$run/summary.txt"
    LC_ALL=C awk -f "$root/lib/handoff.awk" "$run/redraw.csv" >> "$run/summary.txt"
    if [[ -s "$run/load.csv" ]]; then
        LC_ALL=C awk -f "$root/lib/load.awk" "$run/load.csv" >> "$run/summary.txt"
    else
        printf 'No load measurements available.\n' >> "$run/summary.txt"
    fi
    if [[ "$method" == snow ]]; then
        LC_ALL=C awk -F, 'NR>1 && $19>0 {n++; c+=$19; if ($19>peak) peak=$19}
        END {printf "Snow test, %d intermediate frames moved %d flakes in total, peak %d per frame (entire recording).\n",n,c,peak}' "$run/redraw.csv" >> "$run/summary.txt"
    fi
    cat "$run/summary.txt"
elif [[ "$mode" == check ]]; then
    cat "$run/report/summary.txt"
    message "Finished. Open $run/report/summary.txt"
fi
