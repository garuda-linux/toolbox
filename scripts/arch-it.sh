#!/usr/bin/env bash
#   scripts/arch-it.sh [cargo test arguments]   (default: all of the CI job arch-helper-it)
set -euo pipefail
cd "$(dirname "$0")/.."

# shellcheck source=scripts/arch-image.sh
source scripts/arch-image.sh

# The tests share the container's system.
run() {
  "$engine" run --rm \
    --volume "$PWD:/src:ro" \
    --volume garuda-toolbox-it-target:/build/target \
    --volume garuda-toolbox-it-cargo:/build/cargo \
    "$image" \
    cargo test --locked "$@" -- --include-ignored --test-threads=1
}

if [ $# -gt 0 ]; then
  run "$@"
else
  run -p toolbox-system --test arch --test arch_packages --test arch_diagnostics
  run -p toolbox-helper --test arch
fi
