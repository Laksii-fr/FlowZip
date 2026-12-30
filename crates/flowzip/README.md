# flowzip

Extracts a ZIP while it downloads. The archive itself is never saved, so only the extracted files
need disk space.

    flowzip list <url>                  # what is inside, without downloading it
    flowzip get <url> -o <folder>       # run again to go on after a stop
    flowzip get <url> -o <folder> --only "*.png" -c 8

The engine is in `crates/engine` (`src/remotezip.rs` for ZIPs) and the archive writer in
`crates/extract`. GPL-3.0-or-later; credits are in [ATTRIBUTION.md](../../ATTRIBUTION.md).

Tests: `cargo test -p flowzip-engine --no-default-features --test remotezip_whole`, then
`cargo build --release -p flowzip && python3 crates/flowzip/tests/e2e.py target/release/flowzip`.
