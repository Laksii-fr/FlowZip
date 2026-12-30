#!/bin/bash
# What has to hold before a commit: formatted, no warnings, every script parses, the app's tests.
set -eo pipefail
cd "$(dirname "$0")/../../.."
for f in crates/flowzip-app/ui/*.js; do node --check "$f"; done
cargo fmt --all --check
cargo clippy -q -p flowzip-app -p flowzip --all-targets -- -D warnings
if ! out=$(cargo test -q -p flowzip-app -p flowzip 2>&1); then
  echo "$out" | grep -E 'FAILED|panicked|^error|^test result' -A6
  exit 1
fi
echo "$out" | grep '^test result: ok. [1-9]'
