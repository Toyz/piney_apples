#!/usr/bin/env bash
# First launch imports a supported external source into a new profile.
# Later launches keep playing that copy. Never write into the source.
set -euo pipefail
umask 077
root=$(cd -- "$(dirname -- "$0")" && pwd -P)
game=${PINEY_GAME_DIR:-"$root/../piney-apples-data/game"}
data=${XDG_DATA_HOME:-"$HOME/.local/share"}
profile="$data/piney-deck-import"
source_path=${1:-}
message() {
    printf '%s\n' "$1" >&2
    if [[ -n "${DISPLAY:-}${WAYLAND_DISPLAY:-}" && -z "${PINEY_NO_DIALOG:-}" ]]; then
        if command -v kdialog >/dev/null; then
            kdialog --title "Piney Deck • Imported card" --msgbox "$1" || :
        elif command -v zenity >/dev/null; then
            zenity --info --no-markup --title="Piney Deck • Imported card" --text="$1" || :
        fi
    fi
}
fail() { message "$1"; exit 1; }
[[ -x "$root/lib/piney-game" ]] || fail "Build and install deck/lib/piney-game first. See DECK.md in the project root."
if [[ -e "$profile" || -L "$profile" ]]; then
    [[ -z "$source_path" ]] || fail "You already have a separate imported profile. Run PlayFromCard.sh with no arguments to continue. No files were replaced."
    [[ -d "$profile/memcard/slot1" ]] || fail "No card in $profile. Check this folder first. No files were replaced."
else
    [[ -r "$game/infection.disc" && -r "$game/chunks.pak" ]] || fail "Set PINEY_GAME_DIR to the folder with infection.disc and chunks.pak, then try again."
    if [[ -z "$source_path" ]]; then
        if [[ -n "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ]] && command -v kdialog >/dev/null; then
            source_path=$(kdialog --title "Choose a PS2 memory card image or a dhdataNN save" --getopenfilename "$HOME") || exit 0
        elif [[ -n "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ]] && command -v zenity >/dev/null; then
            source_path=$(zenity --file-selection --title="Choose a PS2 card image or dhdataNN save") || exit 0
        else
            fail "Run ./PlayFromCard.sh from Konsole with the path to your PS2 card or save folder after the command."
        fi
    fi
    [[ -n "$source_path" ]] || exit 0
    [[ -r "$source_path" ]] || fail "Cannot read the source. No files were replaced."
    mkdir -p "$data" "$root/private"
    staging=$(mktemp -d "$data/.piney-import-XXXXXX")
    log=$(mktemp "$root/private/import-XXXXXX.log")
    trap 'if [[ -n "$staging" && -d "$staging" ]]; then rm -rf -- "$staging"; fi' EXIT
    unset PINEY_REDRAW_CSV PINEY_LOAD_CSV
    if ! PINEY_HOME="$staging" "$root/lib/piney-game" --game "$game" --volume 1 --card "$staging/memcard/slot1" --import-card "$source_path" >"$log" 2>&1; then
        fail "Import failed. Check that this is a supported PS2 save. The source and Preview card are untouched. Details in $log"
    fi
    [[ -d "$staging/memcard/slot1" ]] || fail "No card was created. See $log"
    printf 'rewind = false\n' > "$staging/settings.toml"
    mv -nT -- "$staging" "$profile"
    [[ ! -e "$staging" ]] || fail "An imported profile already exists. No files were replaced."
    staging=""
    trap - EXIT
    message "Import complete. Open PlayFromCard.sh again to continue this copy. PlayPaced.sh still uses your original Preview card."
fi
exec bash "$root/lib/field.sh" play external
