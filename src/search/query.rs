//! Treat user text as data. Only this module constructs Tantivy queries.
use crate::index::Fields;
use std::io;
use tantivy::{
    query::{BooleanQuery, BoostQuery, ConstScoreQuery, Occur, Query, TermQuery},
    schema::{Field, IndexRecordOption},
    Searcher, Term,
};

type Clause = Box<dyn Query>;

#[derive(Default)]
pub(super) struct Request {
    pub words: Vec<String>,
    pub flags: Vec<String>,
    pub refs: Vec<(String, String)>,
    names: Vec<String>,
}

fn unique<T: PartialEq>(items: &mut Vec<T>, item: T) {
    if !items.contains(&item) {
        items.push(item);
    }
}

fn stop(word: &str) -> bool {
    matches!(
        word,
        "a" | "an"
            | "and"
            | "are"
            | "can"
            | "do"
            | "does"
            | "for"
            | "how"
            | "i"
            | "in"
            | "is"
            | "it"
            | "of"
            | "on"
            | "or"
            | "the"
            | "to"
            | "what"
            | "when"
            | "where"
            | "which"
            | "with"
            | "use"
            | "using"
            | "option"
            | "flag"
            | "support"
            | "differ"
    )
}

pub(super) fn invalid(msg: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, msg)
}

// Expand common wording into manual vocabulary, never into an answer or a
// required filter. Explicit options still have to match literally.
fn related(word: &str) -> (&'static [&'static str], &'static [&'static str]) {
    match word {
        "preview" | "simulate" | "simulation" => (&["trial", "simulate"], &["--dry-run"]),
        "permission" | "permissions" => (&["mode", "symbolic", "permissions"], &[]),
        "logs" | "logging" => (&["journal", "messages"], &[]),
        "service" | "services" => (&["unit", "units"], &["--unit"]),
        "modified" | "modification" => (&["mtime"], &["-mtime"]),
        _ => (&[], &[]),
    }
}

impl Request {
    pub fn matches_alias(&self, alias: &str) -> bool {
        self.refs.iter().any(|(n, s)| alias == format!("{n}({s})"))
            || alias
                .split_once('(')
                .is_some_and(|(name, _)| self.names.iter().any(|n| n == name))
    }

    pub fn parse(input: &str, searcher: &Searcher, f: &Fields) -> io::Result<Self> {
        let mut req = Self::default();
        let mut analyzer = searcher
            .index()
            .tokenizer_for_field(f.content)
            .map_err(io::Error::other)?;
        for raw in input.split_whitespace() {
            let word = raw.trim_matches(['"', '\'', '`', ',', ';', ':', '.', '!']);
            let word = if word == "-?" {
                word
            } else {
                word.trim_end_matches('?')
            };
            if word.starts_with('-') && word.len() > 1 {
                let flag = word.split('=').next().unwrap_or_default();
                unique(&mut req.flags, flag.to_owned());
                continue;
            }
            if let Some((name, section)) = word.strip_suffix(')').and_then(|s| s.rsplit_once('(')) {
                if !name.is_empty()
                    && !section.is_empty()
                    && section.bytes().all(|b| b.is_ascii_alphanumeric())
                {
                    unique(&mut req.refs, (name.to_owned(), section.to_owned()));
                    continue;
                }
            }
            let lower = word.to_lowercase();
            if word.is_empty() || (stop(&lower) && input.trim() != raw) {
                continue;
            }
            // Preserve case-sensitive command names. Accept e.g. SSH if there
            // is no installed manual for that exact spelling.
            for name in [word, lower.as_str()] {
                let exists = |field| {
                    searcher
                        .doc_freq(&Term::from_field_text(field, name))
                        .map_err(io::Error::other)
                };
                if exists(f.name)? > 0 || exists(f.alias)? > 0 {
                    unique(&mut req.names, name.to_string());
                    break;
                }
                if lower == word {
                    break;
                }
            }
            analyzer.token_stream(word).process(&mut |token| {
                if !stop(&token.text) || input.trim() == raw {
                    unique(&mut req.words, token.text.clone());
                }
            });
        }
        if req.refs.len() > 4 || req.words.len().max(req.names.len()) + req.flags.len() > 32 {
            return Err(invalid(
                "use up to 32 search terms and four manual references",
            ));
        }
        if req.words.is_empty()
            && req.refs.is_empty()
            && req.flags.is_empty()
            && req.names.is_empty()
        {
            return Err(invalid("enter a command, option or search term"));
        }
        Ok(req)
    }

    pub fn query(&self, f: &Fields, reference: Option<&(String, String)>) -> BooleanQuery {
        let mut clauses = Vec::new();
        if let Some((name, section)) = reference {
            let direct =
                BooleanQuery::intersection(vec![term(f.name, name), term(f.section, section)]);
            let alias = term(f.alias_with_section, &format!("{name}({section})"));
            clauses.push((Occur::Must, constant(vec![Box::new(direct), alias], 1.0)));
        }
        if !self.flags.is_empty() {
            let flags = self.flags.iter().map(|s| term(f.options, s)).collect();
            clauses.push((Occur::Must, constant(flags, 1.0)));
            // Without a recognized command, require some textual evidence
            // for the other words instead of returning any page with the flag.
            if reference.is_none() && self.names.is_empty() && !self.words.is_empty() {
                let words = self.words.iter().map(|s| term(f.content, s)).collect();
                clauses.push((Occur::Must, constant(words, 1.0)));
            }
        }
        if reference.is_none() && !self.names.is_empty() {
            let names = self
                .names
                .iter()
                .flat_map(|s| [term(f.name, s), term(f.alias, s)])
                .collect();
            let occur =
                if self.flags.is_empty() && self.words != self.names && !self.words.is_empty() {
                    Occur::Should
                } else {
                    Occur::Must
                };
            clauses.push((occur, constant(names, 15.0)));
        }
        for word in &self.words {
            clauses.push((Occur::Should, text(f.content, word, 1.0)));
            clauses.push((Occur::Should, text(f.heading, word, 0.5)));
            clauses.push((
                Occur::Should,
                constant(
                    vec![
                        term(f.options, &format!("--{word}")),
                        term(f.options, &format!("-{word}")),
                    ],
                    14.0,
                ),
            ));
            let (terms, options) = related(word);
            for token in terms {
                clauses.push((Occur::Should, text(f.content, token, 0.75)));
            }
            for opt in options {
                clauses.push((Occur::Should, constant(vec![term(f.options, opt)], 14.0)));
            }
            // Common Linux topics whose manual name is not a prose token.
            // These are weak alternatives to a literal command name.
            let topic = match word.as_str() {
                "permission" | "permissions" => Some("chmod"),
                "service" | "services" => Some("systemctl"),
                "logs" | "logging" => Some("journalctl"),
                _ => None,
            };
            if let Some(name) = topic {
                clauses.push((
                    Occur::Should,
                    constant(vec![term(f.name, name), term(f.alias, name)], 12.0),
                ));
            }
        }
        // Prefer an overview when the user supplied only a manual name.
        if self.flags.is_empty() && (self.words.is_empty() || self.words == self.names) {
            clauses.push((Occur::Should, text(f.heading, "name", 4.0)));
            clauses.push((Occur::Should, text(f.heading, "synopsis", 2.0)));
        }
        BooleanQuery::new(clauses)
    }
}

fn term(field: Field, value: &str) -> Clause {
    Box::new(TermQuery::new(
        Term::from_field_text(field, value),
        IndexRecordOption::Basic,
    ))
}

fn constant(terms: Vec<Clause>, score: f32) -> Clause {
    Box::new(ConstScoreQuery::new(
        Box::new(BooleanQuery::union(terms)),
        score,
    ))
}

fn text(field: Field, value: &str, weight: f32) -> Clause {
    let query = TermQuery::new(
        Term::from_field_text(field, value),
        IndexRecordOption::WithFreqs,
    );
    Box::new(BoostQuery::new(Box::new(query), weight))
}
