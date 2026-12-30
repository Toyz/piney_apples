#!/usr/bin/env bash
set -eu
here=$(cd -- "$(dirname -- "$0")" && pwd -P)
# The standalone kit includes the shared launcher beside these shortcuts.
if [[ ! -f "$here/lib/stride.sh" ]]; then here="$here/../stride"; fi
exec bash "$here/lib/stride.sh" play journal "$@"
