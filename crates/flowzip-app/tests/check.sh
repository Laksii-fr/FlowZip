#!/bin/sh
# What has to hold before a commit: formatted, no warnings, every script parses, the app's tests.
set -e
cd "$(dirname "$0")/../../.."
for f in crates/flowzip-app/ui/*.js; do node --check "$f"; done
cargo fmt --all --check
cargo clippy -q -p flowzip-app -p flowzip --tests -- -D warnings
cargo test -q -p flowzip-app -p flowzip 2>&1 | grep -E '^test result|FAILED|panicked|error' -A4 | tee /tmp/flowzip-check.$$
! grep -qE 'FAILED|panicked|^error' /tmp/flowzip-check.$$; rm -f /tmp/flowzip-check.$$
