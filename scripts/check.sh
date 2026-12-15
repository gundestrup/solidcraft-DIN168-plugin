#!/usr/bin/env sh
# Checks the built package the way Install and a call would refuse it.
set -eu
cd "$(dirname "$0")/.."
CLI="${SOLIDCRAFT_CLI:-/Applications/SolidCraft.app/Contents/MacOS/solidcraft-cli}"
"$CLI" plugin check dist/din168
