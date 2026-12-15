#!/usr/bin/env sh
# Builds the plugin into dist/<id>/, the package folder, and dist/<id>.zip, the
# file you install and release. The zip holds the package without its tests.
# <id> is plugin.json's "id".
set -eu
cd "$(dirname "$0")/.."

for rustup_bin in /opt/homebrew/opt/rustup/bin /usr/local/opt/rustup/bin; do
  if [ -x "$rustup_bin/cargo" ]; then
    PATH="$rustup_bin:$PATH"
    break
  fi
done
export PATH

id=$(sed -n 's/^  "id": *"\([^"]*\)".*/\1/p' plugin.json)
if [ -z "$id" ]; then
  echo 'plugin.json has no "id" line' >&2
  exit 1
fi

cargo build --release --target wasm32-unknown-unknown
rm -rf "dist/$id" "dist/$id.zip"
mkdir -p "dist/$id"
wasm-tools component new "target/wasm32-unknown-unknown/release/din168.wasm" -o "dist/$id/din168.wasm"
cp plugin.json "dist/$id/"
cp -R tests "dist/$id/"

(cd "dist/$id" && zip -qr "../$id.zip" . -x 'tests/*')

# In GitHub Actions, later steps read the id from PLUGIN_ID.
if [ -n "${GITHUB_ENV:-}" ]; then echo "PLUGIN_ID=$id" >> "$GITHUB_ENV"; fi
echo "Built dist/$id/ and dist/$id.zip"
