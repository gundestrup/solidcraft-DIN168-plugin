#!/usr/bin/env sh
# Refreshes .devin/skills/ from the upstream solidcraft repo (skills/ only,
# sparse clone). The copies are gitignored; rerun this after upstream changes.
set -eu
cd "$(dirname "$0")/.."

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

git clone --depth 1 --filter=blob:none --sparse \
  https://github.com/tangency-labs/solidcraft "$tmp/solidcraft" 2>&1 | grep -v '^Cloning' || true
git -C "$tmp/solidcraft" sparse-checkout set skills

rm -rf .devin/skills
mkdir -p .devin/skills
cp -R "$tmp/solidcraft/skills/." .devin/skills/
rm -f .devin/skills/README.md

rev=$(git -C "$tmp/solidcraft" rev-parse --short HEAD)
echo "skills updated to solidcraft@$rev:"
ls .devin/skills
