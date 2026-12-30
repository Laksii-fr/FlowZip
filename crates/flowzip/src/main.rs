//! `flowzip`: a ZIP's files extracted while it downloads, from the command line.

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use anyhow::{Context as _, bail};
use clap::{Parser, Subcommand};
use flowzip::Extraction;
use flowzip_engine::disk::human;
use flowzip_engine::download::State;
use flowzip_engine::remotezip::{self, Entry, Fetch};
use flowzip_engine::{Error, Options};
use indicatif::{ProgressBar, ProgressStyle};

/// Extract a ZIP while it downloads. The archive itself is never saved.
#[derive(Parser)]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Show what is inside a ZIP without downloading it.
    List { url: url::Url },
    /// Download a ZIP and extract it at the same time. Run again to go on after a stop.
    ///
    /// Ends with 0 when everything came out, 2 when some files could not, 1 on an error.
    Get {
        url: url::Url,
        /// The folder to extract into.
        #[arg(short, long, default_value = ".")]
        output: PathBuf,
        /// Only files whose path matches, such as "*.png" or "docs/*" (repeatable).
        #[arg(long, value_name = "GLOB")]
        only: Vec<glob::Pattern>,
        /// The most connections at once.
        #[arg(short, long, default_value_t = 8, value_parser = clap::value_parser!(u32).range(1..=32))]
        connections: u32,
        /// Start even when the files don't fit on the disk.
        #[arg(long)]
        force: bool,
    },
}

#[tokio::main]
async fn main() -> ExitCode {
    let out = match Cli::parse().cmd {
        Cmd::List { url } => list(url).await,
        Cmd::Get {
            url,
            output,
            only,
            connections,
            force,
        } => get(url, output, only, connections, force).await,
    };
    out.unwrap_or_else(|e| {
        eprintln!("error: {e:#}");
        ExitCode::FAILURE
    })
}

async fn list(url: url::Url) -> anyhow::Result<ExitCode> {
    let listing = remotezip::list(&url, &Default::default(), &Options::default(), None).await?;
    println!("{:>10}  {:>10}  NAME", "SIZE", "PACKED");
    let files = listing.entries.iter().filter(|e| e.is_file());
    for e in files.clone() {
        let note = e.refused().map(|w| format!("  ({w})")).unwrap_or_default();
        println!(
            "{:>10}  {:>10}  {}{note}",
            human(e.size),
            human(e.compressed),
            e.name
        );
    }
    let total = files.clone().map(|e| e.size).sum();
    println!(
        "{} files, {} extracted, {} to download",
        files.count(),
        human(total),
        human(listing.size)
    );
    if listing.left_out > 0 {
        println!(
            "{} entries with unsafe names are never extracted",
            listing.left_out
        );
    }
    Ok(ExitCode::SUCCESS)
}

async fn get(
    url: url::Url,
    output: PathBuf,
    only: Vec<glob::Pattern>,
    connections: u32,
    force: bool,
) -> anyhow::Result<ExitCode> {
    let opts = Options {
        max_connections: connections,
        ..Options::default()
    };
    let select = move |e: &Entry| only.is_empty() || only.iter().any(|p| p.matches(&e.name));
    if output.is_dir() {
        flowzip_extract::clear_staging(&output).with_context(|| format!("{}", output.display()))?;
    }
    let run = Extraction::start(url, Default::default(), &output, opts, force, select)
        .with_context(|| format!("{}", output.display()))?;
    let fetch = &run.fetch;
    let end = follow(fetch).await;

    let (files, here) = (fetch.done_count(), run.here().0);
    match end {
        Ok(()) => {}
        Err(Error::Cancelled) => {
            bail!("stopped after {files} files: run the same command to go on")
        }
        Err(e @ Error::NoSpace { .. }) => bail!("{e} (--force starts anyway)"),
        Err(e) if files > 0 => {
            return Err(e).context(format!("stopped after {files} files; run again to go on"));
        }
        Err(e) => return Err(e.into()),
    }
    if run.matched() == 0 && fetch.left_out() == 0 {
        bail!("no file in the ZIP matches");
    }
    let before = match here {
        0 => String::new(),
        n => format!(" ({n} more were there already)"),
    };
    println!("{files} files extracted to {}{before}", output.display());
    let skipped = fetch.skipped();
    for (name, why) in &skipped {
        eprintln!("skipped {name}: {why}");
    }
    if fetch.left_out() > 0 {
        eprintln!(
            "skipped {} links or entries with unsafe names",
            fetch.left_out()
        );
    }
    Ok(match skipped.is_empty() && fetch.left_out() == 0 {
        true => ExitCode::SUCCESS,
        false => ExitCode::from(2),
    })
}

/// Show `fetch`'s progress until it ends; Ctrl+C stops it.
async fn follow(fetch: &Fetch) -> Result<(), Error> {
    let bar = ProgressBar::new(0).with_style(
        ProgressStyle::with_template(
            "{bar:30} {percent:>3}%  {binary_bytes}/{binary_total_bytes}  {binary_bytes_per_sec}  ETA {eta}  {msg}",
        )
        .expect("a valid template"),
    );
    let mut tick = tokio::time::interval(Duration::from_millis(100));
    // One listener for the whole run: a new one each time round would miss a Ctrl+C in between.
    let (mut ctrl_c, mut stopped) = (std::pin::pin!(tokio::signal::ctrl_c()), false);
    loop {
        tokio::select! {
            _ = tick.tick() => {}
            _ = &mut ctrl_c, if !stopped => {
                stopped = true;
                fetch.cancel();
            }
        }
        let snap = fetch.snapshot();
        if let Some(size) = snap.size {
            bar.set_length(size);
            bar.set_position(snap.downloaded);
            bar.set_message(format!("{} files", fetch.done_count()));
        }
        let out = match snap.state {
            State::Done => Ok(()),
            State::Cancelled => Err(Error::Cancelled),
            State::Failed => Err(snap.failure.unwrap_or(Error::Cancelled)),
            _ => continue,
        };
        bar.finish_and_clear();
        return out;
    }
}
