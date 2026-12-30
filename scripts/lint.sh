#!/usr/bin/env sh
# Code quality gate: rustfmt, clippy, shellcheck, markdownlint, py-compile.
set -eu
cd "$(dirname "$0")/.."

for rustup_bin in /opt/homebrew/opt/rustup/bin /usr/local/opt/rustup/bin; do
  if [ -x "$rustup_bin/cargo" ]; then
    PATH="$rustup_bin:$PATH"
    break
  fi
done
export PATH

cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings

for f in scripts/*.sh; do
  shellcheck "$f"
done

if command -v markdownlint-cli2 >/dev/null 2>&1; then
  markdownlint-cli2 "**/*.md"
else
  npx --yes --ignore-scripts markdownlint-cli2@0.23.2 "**/*.md"
fi

python3 -m py_compile \
  scripts/check_parametric_rebuild.py \
  scripts/check_duran_geometry.py \
  scripts/gen_dimension_cases.py \
  scripts/make_annotated.py \
  scripts/make_examples.py \
  scripts/make_images.py \
  scripts/measure_built_parts.py

echo "lint: clean"
