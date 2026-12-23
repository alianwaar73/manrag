//! Run the M1 questions and independently check the citations against installed
//! manuals. Only this evaluation tool re-renders sources. Output is local JSON
//! without excerpts. Judge relevance separately using the CLI and docs/EVALUATION.md.
use clap::Parser;
use manrag::{chunk::chunks, discovery::discover, index::store, render::render, search::search};
use serde_json::json;
use std::{collections::BTreeMap, io, path::PathBuf, time::Instant};

const QUESTIONS: [&str; 10] = [
    "How do I find files modified in the last day?",
    "What does -r do for grep?",
    "How do I create and extract a tar archive?",
    "How do I give the owner execute permission?",
    "How do I see logs for one service?",
    "How do I start or restart a service?",
    "How can I preview an rsync transfer?",
    "How do I choose an SSH identity file?",
    "How do printf(1) and printf(3) differ?",
    "Does grep support --manrag-nonexistent-option?",
];

#[derive(Parser)]
struct Args {
    /// Same directory as manrag index --data-dir.
    #[arg(long)]
    data_dir: Option<PathBuf>,
}

fn main() -> io::Result<()> {
    let data = Args::parse()
        .data_dir
        .map_or_else(store::default_data_dir, Ok)?;
    let mut runs = Vec::new();
    for question in QUESTIONS {
        let start = Instant::now();
        let hits = search(&data, question, 5)?;
        runs.push((question, start.elapsed().as_micros(), hits));
    }

    // Verify after timing and keep only IDs and headings for each distinct
    // source. Never open an unverified path taken from the index.
    let scan = discover()?;
    let mut sources = BTreeMap::new();
    for (_, _, hits) in &runs {
        for hit in hits {
            let path = &hit.source_path;
            if sources.contains_key(path) {
                continue;
            }
            let Some(page) = scan.pages.iter().find(|p| p.source_path == *path) else {
                continue;
            };
            let Ok(text) = render(page) else { continue };
            let ids: BTreeMap<_, _> = chunks(page, &text)
                .map(|c| (c.chunk_id, c.heading))
                .collect();
            sources.insert(path, (page, ids));
        }
    }

    let mut report = Vec::new();
    for (question, micros, hits) in &runs {
        let results: Vec<_> = hits
            .iter()
            .enumerate()
            .map(|(rank, hit)| {
                let verified = sources.get(&hit.source_path).is_some_and(|(page, ids)| {
                    page.page_name == hit.page_name
                        && page.manual_section == hit.manual_section
                        && page.locale == hit.locale
                        && ids.get(&hit.chunk_id) == Some(&hit.heading)
                });
                json!({
                    "rank":rank+1, "page_name":hit.page_name, "manual_section":hit.manual_section,
                    "heading":hit.heading, "path":hit.source_path.to_string_lossy(),
                    "chunk_id":hit.chunk_id, "verified":verified, "score":hit.score,
                    "alias":hit.matched_alias, "locale":hit.locale
                })
            })
            .collect();
        report.push(json!({"question":question, "search_us":micros, "results":results}));
    }
    serde_json::to_writer_pretty(io::stdout().lock(), &report)?;
    Ok(())
}
