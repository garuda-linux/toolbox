#!/usr/bin/env bash
# Fails when changed files add exact clones that HEAD does not have.
set -euo pipefail

if ! command -v jscpd >/dev/null; then
  echo "jscpd not installed, duplicate check skipped"
  exit 0
fi

exec jscpd --changed --kind exact --fail-on-new-clones --no-tips .
