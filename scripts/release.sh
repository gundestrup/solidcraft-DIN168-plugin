#!/usr/bin/env sh
# Verify and publish a GitHub release with the prebuilt package, then the
# SolidCraft Workshop listing is refreshed from GitHub.
# Requires: gh (signed in), the repo pushed, a clean tree on main.
# Usage: scripts/release.sh vX.Y.Z
set -eu
cd "$(dirname "$0")/.."

tag="${1:?usage: scripts/release.sh vX.Y.Z}"
ver="${tag#v}"

jget() { python3 -c "import json,sys; print(json.load(open(sys.argv[1]))[sys.argv[2]])" "$1" "$2"; }

id=$(jget plugin.json id)
manifest_ver=$(jget plugin.json version)
crate_ver=$(sed -n 's/^version = *"\([^"]*\)".*/\1/p' Cargo.toml)
workshop_ver=$(jget solidcraft-workshop.json version)
workshop_asset=$(python3 -c \
  "import json; print(json.load(open('solidcraft-workshop.json'))['files'][0]['asset'])")

[ "$manifest_ver" = "$ver" ] && [ "$crate_ver" = "$ver" ] && \
[ "$workshop_ver" = "$ver" ] || {
  echo "version mismatch: plugin.json=$manifest_ver Cargo.toml=$crate_ver" \
    "workshop.json=$workshop_ver tag=$ver" >&2; exit 1; }

[ -z "$(git status --porcelain)" ] || {
  echo "uncommitted changes — release from a clean tree" >&2; exit 1; }
[ "$(git rev-parse --abbrev-ref HEAD)" = "main" ] || {
  echo "release from main" >&2; exit 1; }

notes=$(awk -v v="## [$ver]" 'index($0, v) == 1 {p=1; next} \
  p && /^## /{exit} p' CHANGELOG.md)
[ -n "$notes" ] || {
  echo "no CHANGELOG.md section for $ver" >&2; exit 1; }

command -v gh >/dev/null || { echo "gh CLI required" >&2; exit 1; }
CLI="${SOLIDCRAFT_CLI:-/Applications/SolidCraft.app/Contents/MacOS/solidcraft-cli}"
host_ver=$("$CLI" --version | awk '{print $NF}')
echo "releasing $tag (verified with SolidCraft $host_ver)"

scripts/lint.sh
scripts/build.sh
scripts/check.sh
scripts/test.sh

# test.sh restamps badges/tested-host.json with the host version just tested.
if [ -n "$(git status --porcelain badges)" ]; then
  git add badges/tested-host.json
  git commit -m "Record tested SolidCraft $host_ver for $tag"
fi

# The workshop/in-app-update zip name is <id>-<version>.zip.
zip="$id-$ver.zip"
[ "$workshop_asset" = "$zip" ] || {
  echo "workshop.json asset is $workshop_asset, expected $zip" >&2; exit 1; }
cp "dist/$id.zip" "dist/$zip"

if git rev-parse -q --verify "refs/tags/$tag" >/dev/null; then
  [ "$(git rev-list -n 1 "$tag")" = "$(git rev-parse HEAD)" ] || {
    echo "$tag is on another commit" >&2; exit 1; }
else
  git tag "$tag"
fi
git push origin main "$tag"

if gh release view "$tag" >/dev/null 2>&1; then
  if gh release view "$tag" --json assets --jq '.assets[].name' \
      | grep -qx "$zip"; then
    echo "$tag already has $zip: left as it is"
  else
    gh release upload "$tag" "dist/$zip"
  fi
else
  gh release create "$tag" "dist/$zip" --verify-tag --title "$tag" \
    --notes "$notes

Verified with SolidCraft $host_ver."
fi
gh release view "$tag" --json url,assets \
  --jq '.url, (.assets[] | "  \(.name), \(.size) bytes")'
echo "now refresh the listing on https://workshop.solidcraft.io from GitHub"
