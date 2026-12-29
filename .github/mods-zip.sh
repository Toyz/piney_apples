#!/usr/bin/env bash
# The example mods as a download, as release.yml makes it:
#   mods-zip.sh VERSION OUT_DIR
# Every mod of mods/ as the commit has it, but for those the program
# brings itself: their ids are read from piney-mods' shipped.rs, so the
# two cannot come apart. With them the licenses and mods-readme.txt.
set -euo pipefail
ver=$1
mkdir -p "$2"
out=$(cd "$2" && pwd)/piney-apples-mods-$ver.zip
here=$(cd "$(dirname "$0")" && pwd)
cd "$here/.."

mapfile -t shipped < <(sed -n 's/^ *given!("\([^"]*\)":.*/\1/p' crates/piney-mods/src/shipped.rs)
[ "${#shipped[@]}" -gt 0 ] || { echo "no mods named in shipped.rs" >&2; exit 1; }
left_out=()
for id in "${shipped[@]}"; do
  [ -f "mods/$id/mod.toml" ] || { echo "no mod mods/$id, which shipped.rs names" >&2; exit 1; }
  left_out+=(":(exclude)mods/$id")
done

readme=$(mktemp -d)
trap 'rm -rf "$readme"' EXIT
sed "s/VERSION/$ver/g" "$here/mods-readme.txt" > "$readme/README.txt"
dir=piney-apples-mods-$ver
git archive --format=zip -o "$out" --prefix="$dir/" --add-file="$readme/README.txt" HEAD \
  mods LICENSE-MIT LICENSE-APACHE "${left_out[@]}"

# As many manifests in it as there are mods left over.
want=$(($(git ls-tree --name-only HEAD mods/ | wc -l) - ${#shipped[@]}))
have=$(unzip -Z1 "$out" | grep -cE "^$dir/mods/[^/]+/mod\.toml$")
if [ "$have" -ne "$want" ]; then
  echo "$out has $have mods, not $want" >&2
  exit 1
fi
echo "$out: $have mods"
