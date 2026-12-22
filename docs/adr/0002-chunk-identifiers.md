# ADR 0002 — Bounded passages and reproducible citation IDs

**Date** 2026-12-22  
**Status** Accepted for M1.4

## Context

M1 search will return a passage with a manual name, section, heading, path and chunk ID. The same installed source should give the same citations after an unchanged rebuild, even in a different process. The future index can reorganize its own document addresses.

## Decision

Iterate over normalized text one logical block at a time. Recognize short, unindented uppercase headings and keep other text under the current heading or `UNSECTIONED`. Option definitions start separate blocks. Continuations inherit the exact flag spellings and heading. Treat indentation and capitalization as heuristics and retain unfamiliar prose for search.

Limit passage content to 4,096 UTF-8 bytes. For a larger block prefer a paragraph boundary after 2,048 bytes, then a line or word boundary, then the last complete character within the limit. Short options can form small passages. Evaluate the sizes against retrieval quality in M1.7.

### Version 1 encoding

Use the following fields in order. Prefix **each field**, including the ordinal, with its byte length encoded as an unsigned 64-bit little-endian integer.

| Field | Bytes |
| --- | --- |
| Source path | Raw Unix path bytes from the canonical source selected by discovery |
| Manual section | UTF-8, preserving suffixes |
| Heading | UTF-8, preserving case |
| Ordinal | Zero-based index within the page, encoded as an unsigned 64-bit little-endian integer |
| Content | UTF-8 of the normalized passage as emitted |

Feed the length-prefixed fields into FNV-1a-128, starting at `0x6c62272e07bb014262b821756295c58d`. For each byte, XOR it into the accumulator, then multiply by `0x0000000001000000000000000000013b` modulo 2¹²⁸. Format the result as `v1-` followed by 32 lowercase hexadecimal digits. A [fixed test vector](../../tests/chunk.rs) checks the encoding.

## Consequences

This non-cryptographic identifier needs no additional runtime library. Its purpose is citation lookup. Retain full provenance alongside the ID and verify it when resolving a citation. A change to the source timestamp alone preserves the ID. Moving a source or inserting earlier chunks can change it. Version the encoding and rebuild the index if the ID scheme changes.
