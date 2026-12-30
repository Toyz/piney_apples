#!/usr/bin/env bash
# Preview 1 shortcuts, graphics check and benchmark. See field.sh for Paced and Snow.
set -euo pipefail
umask 077
mode=$1
rate=$2
shift 2
root=$(cd -- "$(dirname -- "$0")/.." && pwd -P)
cd -- "$root"
bin="$root/lib/piney-game"
game=${PINEY_GAME_DIR:-"$root/../piney-apples-data/game"}
scale=${1:-3}
detail=${2:-original}
message() {
    printf '%s\n' "$1" >&2
    if [[ -n "${DISPLAY:-}${WAYLAND_DISPLAY:-}" && -z "${PINEY_NO_DIALOG:-}" ]]; then
        if command -v kdialog >/dev/null; then
            kdialog --title 'Piney Deck • preview 1' --msgbox "$1" || :
        elif command -v zenity >/dev/null; then
            zenity --info --no-markup --title='Piney Deck • preview 1' --text="$1" || :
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
case "$detail" in
    original|full) ;;
    *) fail "The optional second argument is original or full." ;;
esac
[[ -x "$bin" ]] || fail "The Linux program needs execute permission. See START-HERE.txt."
if [[ "$mode" != check && ( ! -r "$game/infection.disc" || ! -r "$game/chunks.pak" ) ]]; then
    fail "Can't find Infection. Set PINEY_GAME_DIR to the folder with infection.disc and chunks.pak."
fi
mkdir -p "$root/results"
run=$(mktemp -d "$root/results/$(date +%Y%m%d-%H%M%S)-$mode$rate-${scale}x-XXXXXX")
unset PINEY_REDRAW_CSV
export PINEY_HOME="$run/test-home"
args=()
case "$mode" in
    play|trial)
        args=(--game "$game" --volume 1 --renderer modern --deck-rate "$rate" --fps-cap 0 --no-vsync --fullscreen)
        if [[ "$detail" == original ]]; then
            args+=(--deck-original-detail)
        fi
        if [[ "$mode" == trial ]]; then
            mkdir "$PINEY_HOME"
            printf 'rewind = false\nfast_forward_button = "none"\n' > "$PINEY_HOME/settings.toml"
            export PINEY_REDRAW_CSV="$run/redraw.csv"
            args+=(--mode world:0 --no-events --no-card)
        else
            export PINEY_HOME="${XDG_DATA_HOME:-$HOME/.local/share}/piney-deck-preview"
            mkdir -p "$PINEY_HOME"
            if [[ ! -e "$PINEY_HOME/settings.toml" ]]; then
                (set -C; printf 'rewind = false\n' >"$PINEY_HOME/settings.toml") || fail "Could not create the separate settings file."
            fi
            args+=(--mode game --card "$PINEY_HOME/memcard/slot1")
        fi
        ;;
    check) args=(--probe-check "$run/report");;
    bench) args=(--game "$game" --town-bench "$run/report");;
    *) fail "Unknown shortcut.";;
esac
printf 'Piney Deck preview 1   %s   %s   %sx\nOutput in %s\n' "$mode" "$rate" "$scale" "$run"
if ! "$bin" "${args[@]}" --render-scale "$scale" > "$run/local.log" 2>&1; then
    tail -12 "$run/local.log" >&2
    fail "The preview stopped. See $run/local.log. The original launcher remains separate."
fi
if [[ "$mode" == trial ]]; then
    [[ -s "$run/redraw.csv" ]] || fail "No timing trace was recorded. See $run/local.log."
    LC_ALL=C awk -v target="$rate" -v scale="$scale" -v detail="$detail" -f "$root/lib/summary.awk" "$run/redraw.csv" > "$run/summary.txt"
    cat "$run/summary.txt"
elif [[ "$mode" == bench || "$mode" == check ]]; then
    cat "$run/report/summary.txt"
    message "Finished. Open $run/report/summary.txt"
fi
