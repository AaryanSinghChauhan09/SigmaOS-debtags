// SPDX-License-Identifier: GPL-3.0-or-later
#![forbid(unsafe_code)]
//! debtags — query the SigmaOS debtags tag database.

use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

use sigmaos_debtags::{is_subtag_of, parse_tag_patch, search, DebtagsDb, Xtags, TAG_SEP};

const USAGE: &str = "usage: debtags [options] <command> [args]\n\
\x20  tag ls [PREFIX]      list tags, optionally under PREFIX\n\
\x20  tag show TAG         show packages carrying TAG (incl. subtags)\n\
\x20  show PACKAGE         show tags for PACKAGE\n\
\x20  related PACKAGE      show packages sharing tags with PACKAGE\n\
\x20  grep TAG             list packages matching TAG\n\
\x20  check                validate tag syntax and xtags vocabulary\n\
\x20  rollup [PREFIX]      show rolled-up package counts across tag hierarchy\n\
\x20  apply-patch FILE     apply a +tag/-tag patch file and print database\n\
\x20  search QUERY         search tags, descriptions, and package names\n\
\x20  dump                 print the canonical debtags database\n\
\x20  stats                package/tag counts\n\
\x20options:\n\
\x20      --debtags=FILE   tag database file (default /var/lib/debtags/debtags)\n\
\x20      --xtags=FILE     extended-tag descriptions (default /var/lib/debtags/xtags)\n\
\x20      --patch=FILE     apply vendor/patch overlay before running command\n\
\x20      --no-subtags     tag show: exact tag matches only\n\
\x20      --json           emit JSON output\n\
\x20      --dry-run        validate inputs without mutating state\n\
\x20  -V, --version        print version\n\
\x20  -h, --help           this help\n";

const DEFAULT_DEBTAGS: &str = "/var/lib/debtags/debtags";
const DEFAULT_XTAGS: &str = "/var/lib/debtags/xtags";

fn json_esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

fn main() -> ExitCode {
    let mut debtags_file = PathBuf::from(DEFAULT_DEBTAGS);
    let mut xtags_file = PathBuf::from(DEFAULT_XTAGS);
    let mut patch_files: Vec<PathBuf> = Vec::new();
    let mut no_subtags = false;
    let mut json = false;
    let mut dry_run = false;
    let mut positional: Vec<String> = Vec::new();

    for arg in env::args().skip(1) {
        if arg == "-h" || arg == "--help" {
            print!("{USAGE}");
            return ExitCode::SUCCESS;
        } else if arg == "-V" || arg == "--version" {
            println!("sigmaos-debtags {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        } else if let Some(v) = arg.strip_prefix("--debtags=") {
            debtags_file = PathBuf::from(v);
        } else if let Some(v) = arg.strip_prefix("--xtags=") {
            xtags_file = PathBuf::from(v);
        } else if let Some(v) = arg.strip_prefix("--patch=") {
            patch_files.push(PathBuf::from(v));
        } else if arg == "--no-subtags" {
            no_subtags = true;
        } else if arg == "--json" {
            json = true;
        } else if arg == "--dry-run" {
            dry_run = true;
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
    let mut db = match DebtagsDb::parse(&db_text) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("debtags: {e}");
            return ExitCode::FAILURE;
        }
    };
    for pfile in &patch_files {
        let ptext = match fs::read_to_string(pfile) {
            Ok(t) => t,
            Err(e) => {
                eprintln!("debtags: {}: {e}", pfile.display());
                return ExitCode::FAILURE;
            }
        };
        match parse_tag_patch(&ptext) {
            Ok(ops) => db.apply_patch(&ops),
            Err(e) => {
                eprintln!("debtags: {}: {e}", pfile.display());
                return ExitCode::FAILURE;
            }
        }
    }
    let xtags = fs::read_to_string(&xtags_file)
        .ok()
        .and_then(|t| Xtags::parse(&t).ok());

    let cmd = positional[0].as_str();
    let rest = &positional[1..];
    match cmd {
        "tag" => match rest.first().map(|s| s.as_str()) {
            Some("ls") => cmd_tag_ls(&db, rest.get(1).map(|s| s.as_str()), &xtags, json),
            Some("show") => {
                let Some(tag) = rest.get(1) else {
                    eprintln!("debtags: tag show requires a tag");
                    return ExitCode::from(2);
                };
                cmd_tag_show(&db, tag, no_subtags, json)
            }
            _ => {
                eprint!("{USAGE}");
                ExitCode::from(2)
            }
        },
        "show" => {
            let Some(pkg) = rest.first() else {
                eprintln!("debtags: show requires a package name");
                return ExitCode::from(2);
            };
            cmd_show_pkg(&db, pkg, json)
        }
        "related" => {
            let Some(pkg) = rest.first() else {
                eprintln!("debtags: related requires a package name");
                return ExitCode::from(2);
            };
            cmd_related(&db, pkg, json)
        }
        "grep" => {
            let Some(tag) = rest.first() else {
                eprintln!("debtags: grep requires a tag");
                return ExitCode::from(2);
            };
            cmd_tag_show(&db, tag, no_subtags, json)
        }
        "check" => {
            let warnings = db.check(xtags.as_ref());
            if json {
                let items: Vec<String> = warnings
                    .iter()
                    .map(|w| format!("\"{}\"", json_esc(w)))
                    .collect();
                println!(
                    "{{\"ok\":{},\"warnings\":[{}]}}",
                    warnings.is_empty(),
                    items.join(",")
                );
            } else if warnings.is_empty() {
                println!("ok: {} packages checked", db.len());
            } else {
                for w in &warnings {
                    println!("warning: {w}");
                }
            }
            if warnings.is_empty() {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        "rollup" => {
            let counts = db.rollup_counts(rest.first().map(|s| s.as_str()));
            if counts.is_empty() {
                eprintln!("debtags: no tags matched");
                return ExitCode::FAILURE;
            }
            for (tag, count) in counts {
                println!("{tag}\t{count}");
            }
            ExitCode::SUCCESS
        }
        "apply-patch" => {
            let Some(pfile) = rest.first() else {
                eprintln!("debtags: apply-patch requires a file");
                return ExitCode::from(2);
            };
            let ptext = match fs::read_to_string(pfile) {
                Ok(t) => t,
                Err(e) => {
                    eprintln!("debtags: {pfile}: {e}");
                    return ExitCode::FAILURE;
                }
            };
            match parse_tag_patch(&ptext) {
                Ok(ops) => {
                    if dry_run {
                        println!("dry-run: {} patch operation(s) validated", ops.len());
                        return ExitCode::SUCCESS;
                    }
                    db.apply_patch(&ops);
                    print!("{}", db.render());
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("debtags: {pfile}: {e}");
                    ExitCode::FAILURE
                }
            }
        }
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
            if json {
                println!(
                    "{{\"packages\":{},\"tags\":{}}}",
                    db.len(),
                    db.all_tags().len()
                );
            } else {
                println!("packages: {}", db.len());
                println!("tags: {}", db.all_tags().len());
            }
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("debtags: unknown command {cmd:?}");
            eprint!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

fn cmd_show_pkg(db: &DebtagsDb, pkg: &str, json: bool) -> ExitCode {
    let Some(tags) = db.tags_for(pkg) else {
        eprintln!("debtags: package {pkg:?} not found");
        return ExitCode::FAILURE;
    };
    if json {
        let items: Vec<String> = tags
            .iter()
            .map(|t| format!("\"{}\"", json_esc(t)))
            .collect();
        println!(
            "{{\"package\":\"{}\",\"tags\":[{}]}}",
            json_esc(pkg),
            items.join(",")
        );
    } else {
        let list: Vec<&str> = tags.iter().map(String::as_str).collect();
        println!("{pkg}: {}", list.join(", "));
    }
    ExitCode::SUCCESS
}

fn cmd_related(db: &DebtagsDb, pkg: &str, json: bool) -> ExitCode {
    let related = db.related(pkg, 10);
    if related.is_empty() {
        eprintln!("debtags: no related packages for {pkg:?}");
        return ExitCode::FAILURE;
    }
    if json {
        let items: Vec<String> = related
            .iter()
            .map(|(p, score)| {
                format!(
                    "{{\"package\":\"{}\",\"shared_tags\":{score}}}",
                    json_esc(p)
                )
            })
            .collect();
        println!(
            "{{\"package\":\"{}\",\"related\":[{}]}}",
            json_esc(pkg),
            items.join(",")
        );
    } else {
        for (p, score) in related {
            println!("{p}\t{score}");
        }
    }
    ExitCode::SUCCESS
}

fn cmd_tag_ls(db: &DebtagsDb, prefix: Option<&str>, xtags: &Option<Xtags>, json: bool) -> ExitCode {
    let tags = db.all_tags();
    let mut matched = Vec::new();
    for tag in &tags {
        if let Some(p) = prefix {
            let p = p.trim_end_matches(TAG_SEP);
            if tag != p && !is_subtag_of(tag, p) {
                continue;
            }
        }
        matched.push(tag.clone());
    }
    if matched.is_empty() {
        eprintln!("debtags: no tags matched");
        return ExitCode::FAILURE;
    }
    if json {
        let items: Vec<String> = matched
            .iter()
            .map(|t| format!("\"{}\"", json_esc(t)))
            .collect();
        println!("{{\"tags\":[{}]}}", items.join(","));
    } else {
        for tag in matched {
            match xtags.as_ref().and_then(|x| x.describe(&tag)) {
                Some(d) => println!("{tag}\t{d}"),
                None => println!("{tag}"),
            }
        }
    }
    ExitCode::SUCCESS
}

fn cmd_tag_show(db: &DebtagsDb, tag: &str, no_subtags: bool, json: bool) -> ExitCode {
    let pkgs = db.packages_with(tag, !no_subtags);
    if pkgs.is_empty() {
        eprintln!("debtags: no packages tagged {tag:?}");
        return ExitCode::FAILURE;
    }
    if json {
        let items: Vec<String> = pkgs
            .iter()
            .map(|p| format!("\"{}\"", json_esc(p)))
            .collect();
        println!(
            "{{\"tag\":\"{}\",\"packages\":[{}]}}",
            json_esc(tag),
            items.join(",")
        );
    } else {
        for p in pkgs {
            println!("{p}");
        }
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
