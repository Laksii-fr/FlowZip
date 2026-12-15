# flowzip

Extracts a ZIP while it downloads. The archive itself is never saved, so only the extracted files
need disk space.

    flowzip list <url>                  # what is inside, without downloading it
    flowzip get <url> -o <folder>       # run again to go on after a stop
    flowzip get <url> -o <folder> --only "*.png" -c 8

Built on [Mister Download Manager](https://github.com/anefzaoui/misterdownloadmanager)'s engine
(`crates/engine/src/remotezip.rs`) and archive writer (`crates/extract`), GPL-3.0-or-later.

Tests: `cargo test -p mdm-engine --no-default-features --test remotezip_whole`, then
`cargo build --release -p flowzip && python3 crates/flowzip/tests/e2e.py target/release/flowzip`.
