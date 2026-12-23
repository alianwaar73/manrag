# ADR 0005 — Ranked passages from a committed Tantivy index

Accepted for M1.7, 23 December 2026.

## Context

Prose questions benefit from full-text ranking. Linux options depend on punctuation and case. Tokenizing `-r` and `-R` as prose loses that distinction. Commands can also share a spelling across sections, providers and translations.

## Decision

Reuse the [v1 schema](0003-tantivy-index.md) and the same snapshot validation as `status`. Open one Tantivy searcher per request. Search never walks the manual tree or invokes a formatter. The index directory needs permission for Tantivy's lock files.

Build typed query clauses from plain input. User text cannot select arbitrary fields or invoke query syntax. Limit input to 512 bytes, 32 terms and four explicit references. Return 1–20 requested results, with five by default, subject to available evidence.

- Rank body and heading terms with BM25. Rare words contribute more, repetitions have diminishing returns and length normalization limits the advantage of long passages. Weight the body at 1 and the heading at 0.5.
- Give a matching command or alias 15 points. Require a recognized name for a simple name lookup or when combined with literal flags. A name in ordinary prose can be incidental. Favor NAME and SYNOPSIS for overview queries.
- Require a literal option from the query when present. Keep its case and discard an attached `=value`. Several flags are alternatives. Match the indexed option block, including its continuation chunks. An unrecognized flag alone cannot fall back to generic prose.
- Match each explicit `name(section)` against a canonical pair or a complete alias. Alternate the ranked lists in input order so a prolific section cannot crowd out the other one.
- Use a small English vocabulary in [query.rs](../../src/search/query.rs) to add optional terms, options and commands. For example, “preview” can match `--dry-run`. Option suggestions receive 14 points and topic commands receive 12. These weights were adjusted using the [M1 cases](../EVALUATION.md). They can favor unrelated commands on new questions.

Collect at most `max(20, 4 × limit)` candidates per list. Within that pool, multiply localized scores by 0.7 to prefer default manuals, then break ties by stable chunk ID. Collapse identical displayed evidence for the same name, section and heading. This bounds work but can hide alternate providers or translations. The index retains their metadata.

Return a `Vec<SearchHit>` with owned citation fields and a Unicode excerpt of up to 280 characters plus ellipses. The vector remains usable after the searcher closes. The CLI displays these values and distinguishes an empty vector from an error via Rust's `Result`. Scores only order results within a list. They express no confidence about command safety or correctness.

## Consequences

No additional dependency, model, schema migration or rebuilt index is needed. Queries depend on how well the last refresh captured the installed pages. Unusual option layouts, omitted pages and English vocabulary gaps can hide useful evidence. Reassess ranking and language preferences on separate queries before drawing conclusions about general retrieval quality.
