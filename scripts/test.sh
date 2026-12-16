#!/usr/bin/env sh
# Runs the plugin's tests/*.json cases on the real host (build first).
set -eu
cd "$(dirname "$0")/.."
CLI="${SOLIDCRAFT_CLI:-/Applications/SolidCraft.app/Contents/MacOS/solidcraft-cli}"
TEST_ROOT="$(mktemp -d "${TMPDIR:-/tmp}/din168-plugin-test.XXXXXX")"
OUT_DIR="${DIN168_TEST_OUT:-$TEST_ROOT/out}"
PACKAGE="$TEST_ROOT/din168"
mkdir -p "$PACKAGE"
cp plugin.json "$PACKAGE/"
cp dist/din168/din168.wasm "$PACKAGE/"
cp -R tests "$PACKAGE/"
mkdir -p "$OUT_DIR"
"$CLI" plugin check "$PACKAGE"
"$CLI" plugin test "$PACKAGE" --require-cases --out "$OUT_DIR" "$@"
python3 scripts/check_duran_geometry.py "$CLI" "$OUT_DIR/build-duran-lid.sc"
python3 scripts/check_parametric_rebuild.py "$CLI"

# All cases passed (set -e): record the host version they ran on for the
# README's shields.io endpoint badge (badges/tested-host.json, committed).
host_ver=$("$CLI" --version | awk '{print $NF}')
mkdir -p badges
printf '{"schemaVersion":1,"label":"tested on SolidCraft","message":"%s","color":"brightgreen"}\n' \
  "$host_ver" > badges/tested-host.json
echo "badge: tested on SolidCraft $host_ver"
