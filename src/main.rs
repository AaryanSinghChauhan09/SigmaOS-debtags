// SPDX-License-Identifier: GPL-3.0-or-later
#![forbid(unsafe_code)]
//! debtags — query the SigmaOS debtags tag database.

use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

use sigmaos_debtags::{is_subtag_of, search, DebtagsDb, Xtags, TAG_SEP};

const USAGE: &str = "usage: debtags [options] <command> [args]\n\
\x20  tag ls [PREFIX]      list tags, optionally under PREFIX\n\
\x20  tag show TAG         show packages carrying TAG (incl. subtags)\n\
\x20  search QUERY         search tags, descriptions, and package names\n\
\x20  dump                 print the canonical debtags database\n\
\x20  stats                package/tag counts\n\
\x20options:\n\
\x20      --debtags=FILE   tag database file (default /var/lib/debtags/debtags)\n\
\x20      --xtags=FILE     extended-tag descriptions (default /var/lib/debtags/xtags)\n\
\x20      --no-subtags     tag show: exact tag matches only\n\
\x20  -h, --help           this help\n";

const DEFAULT_DEBTAGS: &str = "/var/lib/debtags/debtags";
const DEFAULT_XTAGS: &str = "/var/lib/debtags/xtags";

fn main() -> ExitCode {
    let mut debtags_file = PathBuf::from(DEFAULT_DEBTAGS);
    let mut xtags_file = PathBuf::from(DEFAULT_XTAGS);
    let mut no_subtags = false;
    let mut positional: Vec<String> = Vec::new();

    for arg in env::args().skip(1) {
        if arg == "-h" || arg == "--help" {
            print!("{USAGE}");
            return ExitCode::SUCCESS;
        } else if let Some(v) = arg.strip_prefix("--debtags=") {
            debtags_file = PathBuf::from(v);
        } else if let Some(v) = arg.strip_prefix("--xtags=") {
            xtags_file = PathBuf::from(v);
        } else if arg == "--no-subtags" {
            no_subtags = true;
        } else if arg.starts_with('-') {
            eprintln!("debtags: unknown option {arg}");
            eprint!("{USAGE}");
            return ExitCode::from(2);
        } else {
            positional.push(arg);
        }
    }

    if positional.is_empty() {
        eprint!("{USAGE}");
        return ExitCode::from(2);
    }

    let db_text = match fs::read_to_string(&debtags_file) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("debtags: {}: {e}", debtags_file.display());
            return ExitCode::FAILURE;
        }
    };
    let db = match DebtagsDb::parse(&db_text) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("debtags: {e}");
            return ExitCode::FAILURE;
        }
    };
    let xtags = fs::read_to_string(&xtags_file)
        .ok()
        .and_then(|t| Xtags::parse(&t).ok());

    let cmd = positional[0].as_str();
    let rest = &positional[1..];
    match cmd {
        "tag" => match rest.first().map(|s| s.as_str()) {
            Some("ls") => cmd_tag_ls(&db, rest.get(1).map(|s| s.as_str()), &xtags),
            Some("show") => {
                let Some(tag) = rest.get(1) else {
                    eprintln!("debtags: tag show requires a tag");
                    return ExitCode::from(2);
                };
                cmd_tag_show(&db, tag, no_subtags)
            }
            _ => {
                eprint!("{USAGE}");
                ExitCode::from(2)
            }
        },
        "search" => {
            let Some(q) = rest.first() else {
                eprintln!("debtags: search requires a query");
                return ExitCode::from(2);
            };
            cmd_search(&db, xtags.as_ref(), q)
        }
        "dump" => {
            print!("{}", db.render());
            ExitCode::SUCCESS
        }
        "stats" => {
            println!("packages: {}", db.len());
            println!("tags: {}", db.all_tags().len());
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("debtags: unknown command {cmd:?}");
            eprint!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

fn cmd_tag_ls(db: &DebtagsDb, prefix: Option<&str>, xtags: &Option<Xtags>) -> ExitCode {
    let tags = db.all_tags();
    let mut shown = 0usize;
    for tag in &tags {
        if let Some(p) = prefix {
            let p = p.trim_end_matches(TAG_SEP);
            if tag != p && !is_subtag_of(tag, p) {
                continue;
            }
        }
        // show only tags at the requested depth level: for prefix "a::b",
        // print tags whose parent chain reaches it — simplest useful
        // behavior: print all matching subtags plus the prefix itself.
        match xtags.as_ref().and_then(|x| x.describe(tag)) {
            Some(d) => println!("{tag}\t{d}"),
            None => println!("{tag}"),
        }
        shown += 1;
    }
    if shown == 0 {
        eprintln!("debtags: no tags matched");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn cmd_tag_show(db: &DebtagsDb, tag: &str, no_subtags: bool) -> ExitCode {
    let pkgs = db.packages_with(tag, !no_subtags);
    if pkgs.is_empty() {
        eprintln!("debtags: no packages tagged {tag:?}");
        return ExitCode::FAILURE;
    }
    for p in pkgs {
        println!("{p}");
    }
    ExitCode::SUCCESS
}

fn cmd_search(db: &DebtagsDb, xtags: Option<&Xtags>, query: &str) -> ExitCode {
    let hits = search(db, xtags, query);
    if hits.is_empty() {
        eprintln!("debtags: no matches for {query:?}");
        return ExitCode::FAILURE;
    }
    for h in hits {
        match h.description {
            Some(d) => println!("{}\t{}\t{}", h.kind, h.name, d),
            None => println!("{}\t{}", h.kind, h.name),
        }
    }
    ExitCode::SUCCESS
}
