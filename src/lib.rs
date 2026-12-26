//! debtags(1)-compatible tag database for the SigmaOS Debian-compat layer.
//!
//! Parses the debtags tag store (`/var/lib/debtags/debtags`): one
//! `package: tag tag ...` line per package, tags hierarchically
//! separated by `::` (e.g. `use::webapp`, `implemented-in::rust`).
//! Also parses the extended-tag description file (`xtags`) mapping
//! tags to short descriptions, and provides hierarchy-aware queries:
//! tag listing, subtag matching, package lookup, and substring search.
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// Errors produced while parsing debtags data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DbtError {
    /// A line that is neither blank, comment, nor `pkg: tags`.
    BadLine(usize, String),
    /// A line with a missing package name or tag list.
    EmptyField(usize, String),
}

impl fmt::Display for DbtError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DbtError::BadLine(n, l) => write!(f, "line {}: not a debtags entry: {:?}", n + 1, l),
            DbtError::EmptyField(n, l) => {
                write!(f, "line {}: missing package or tags: {:?}", n + 1, l)
            }
        }
    }
}

impl std::error::Error for DbtError {}

/// Package → tag set database parsed from a debtags file.
#[derive(Debug, Default, Clone)]
pub struct DebtagsDb {
    /// package name → set of tags.
    pub tags: BTreeMap<String, BTreeSet<String>>,
}

impl DebtagsDb {
    /// Parse debtags file content. Blank lines and `#` comments are
    /// skipped. Each entry is `package: tag tag ...`.
    pub fn parse(text: &str) -> Result<Self, DbtError> {
        let mut db = DebtagsDb::default();
        for (i, raw) in text.lines().enumerate() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((pkg, tags)) = line.split_once(':') else {
                return Err(DbtError::BadLine(i, raw.to_string()));
            };
            let pkg = pkg.trim();
            if pkg.is_empty() {
                return Err(DbtError::EmptyField(i, raw.to_string()));
            }
            let set = db.tags.entry(pkg.to_string()).or_default();
            for t in tags.split_whitespace() {
                set.insert(t.to_string());
            }
            if set.is_empty() {
                return Err(DbtError::EmptyField(i, raw.to_string()));
            }
        }
        Ok(db)
    }

    /// All packages carrying `tag`, including packages carrying any
    /// subtag (`tag::...`) when `include_subtags` is set.
    pub fn packages_with(&self, tag: &str, include_subtags: bool) -> Vec<String> {
        let mut out = Vec::new();
        for (pkg, tags) in &self.tags {
            let hit = tags
                .iter()
                .any(|t| t == tag || (include_subtags && is_subtag_of(t, tag)));
            if hit {
                out.push(pkg.clone());
            }
        }
        out
    }

    /// Every distinct tag used in the database.
    pub fn all_tags(&self) -> BTreeSet<String> {
        self.tags.values().flatten().cloned().collect()
    }

    /// Canonical debtags rendering (sorted packages, sorted tags).
    pub fn render(&self) -> String {
        let mut out = String::new();
        for (pkg, tags) in &self.tags {
            out.push_str(pkg);
            out.push(':');
            for t in tags {
                out.push(' ');
                out.push_str(t);
            }
            out.push('\n');
        }
        out
    }

    /// Number of tagged packages.
    pub fn len(&self) -> usize {
        self.tags.len()
    }

    /// True when no packages are tagged.
    pub fn is_empty(&self) -> bool {
        self.tags.is_empty()
    }

    /// Apply a sequence of `+tag`/`-tag` patch operations to the database.
    pub fn apply_patch(&mut self, ops: &[TagPatchOp]) {
        for op in ops {
            match op {
                TagPatchOp::Add { package, tag } => {
                    self.tags
                        .entry(package.clone())
                        .or_default()
                        .insert(tag.clone());
                }
                TagPatchOp::Remove { package, tag } => {
                    if let Some(set) = self.tags.get_mut(package) {
                        set.remove(tag);
                        if set.is_empty() {
                            self.tags.remove(package);
                        }
                    }
                }
            }
        }
    }

    /// Compute rolled-up package counts across the `::` tag hierarchy.
    /// Each package is counted once per tag and once per ancestor facet.
    pub fn rollup_counts(&self, prefix: Option<&str>) -> BTreeMap<String, usize> {
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        let norm_prefix = prefix.map(|p| p.trim_end_matches(TAG_SEP));
        for tags in self.tags.values() {
            let mut pkg_closure = BTreeSet::new();
            for tag in tags {
                pkg_closure.insert(tag.clone());
                for anc in ancestors(tag) {
                    pkg_closure.insert(anc.to_string());
                }
            }
            for tag in pkg_closure {
                if let Some(p) = norm_prefix {
                    if tag != p && !is_subtag_of(&tag, p) {
                        continue;
                    }
                }
                *counts.entry(tag).or_insert(0) += 1;
            }
        }
        counts
    }

    /// Return the tag set for a single package, if present.
    pub fn tags_for(&self, package: &str) -> Option<&BTreeSet<String>> {
        self.tags.get(package)
    }

    /// Return packages sharing at least one tag with `package`, sorted by shared-tag overlap descending.
    pub fn related(&self, package: &str, limit: usize) -> Vec<(String, usize)> {
        let Some(target) = self.tags.get(package) else {
            return Vec::new();
        };
        let mut scored: Vec<(String, usize)> = self
            .tags
            .iter()
            .filter(|(pkg, _)| pkg.as_str() != package)
            .filter_map(|(pkg, tags)| {
                let overlap = target.intersection(tags).count();
                if overlap > 0 {
                    Some((pkg.clone(), overlap))
                } else {
                    None
                }
            })
            .collect();
        scored.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        scored.truncate(limit);
        scored
    }

    /// Validate database tags against well-formedness (`facet::tag`) and optional vocabulary (`xtags`).
    pub fn check(&self, xtags: Option<&Xtags>) -> Vec<String> {
        let mut warnings = Vec::new();
        for (pkg, tags) in &self.tags {
            for tag in tags {
                if !tag.contains(TAG_SEP) {
                    warnings.push(format!("{pkg}: tag '{tag}' missing '::' facet separator"));
                }
                if let Some(xt) = xtags {
                    if !xt.descriptions.contains_key(tag) {
                        warnings.push(format!("{pkg}: unknown tag '{tag}' not in xtags"));
                    }
                }
            }
        }
        warnings
    }
}

/// One delta operation from a debtags patch/vendor overlay file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TagPatchOp {
    Add { package: String, tag: String },
    Remove { package: String, tag: String },
}

/// Parse a debtags patch file (`package: +tag1, -tag2` or space-separated).
pub fn parse_tag_patch(text: &str) -> Result<Vec<TagPatchOp>, DbtError> {
    let mut ops = Vec::new();
    for (i, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((pkg, deltas)) = line.split_once(':') else {
            return Err(DbtError::BadLine(i, raw.to_string()));
        };
        let pkg = pkg.trim();
        if pkg.is_empty() {
            return Err(DbtError::EmptyField(i, raw.to_string()));
        }
        let mut line_ops = 0usize;
        for tok in deltas.split(|c: char| c.is_whitespace() || c == ',') {
            if tok.is_empty() {
                continue;
            }
            if let Some(tag) = tok.strip_prefix('+') {
                if tag.is_empty() {
                    return Err(DbtError::EmptyField(i, raw.to_string()));
                }
                ops.push(TagPatchOp::Add {
                    package: pkg.to_string(),
                    tag: tag.to_string(),
                });
                line_ops += 1;
            } else if let Some(tag) = tok.strip_prefix('-') {
                if tag.is_empty() {
                    return Err(DbtError::EmptyField(i, raw.to_string()));
                }
                ops.push(TagPatchOp::Remove {
                    package: pkg.to_string(),
                    tag: tag.to_string(),
                });
                line_ops += 1;
            } else {
                return Err(DbtError::BadLine(i, raw.to_string()));
            }
        }
        if line_ops == 0 {
            return Err(DbtError::EmptyField(i, raw.to_string()));
        }
    }
    Ok(ops)
}

/// Extended-tag descriptions parsed from an `xtags` file:
/// `tag: description` lines (tag may contain `::` hierarchy).
#[derive(Debug, Default, Clone)]
pub struct Xtags {
    /// tag → description.
    pub descriptions: BTreeMap<String, String>,
}

impl Xtags {
    /// Parse xtags content. `#` comments and blank lines skipped.
    pub fn parse(text: &str) -> Result<Self, DbtError> {
        let mut xt = Xtags::default();
        for (i, raw) in text.lines().enumerate() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            // Tags may contain `::` (colon pairs) — the description
            // separator is a colon followed by whitespace (or EOL).
            let Some(sep) = xtags_separator(line) else {
                return Err(DbtError::BadLine(i, raw.to_string()));
            };
            let (tag, desc) = line.split_at(sep);
            let tag = tag.trim();
            let desc = desc[1..].trim();
            if tag.is_empty() {
                return Err(DbtError::EmptyField(i, raw.to_string()));
            }
            xt.descriptions.insert(tag.to_string(), desc.to_string());
        }
        Ok(xt)
    }

    /// Description for `tag`, if known.
    pub fn describe(&self, tag: &str) -> Option<&str> {
        self.descriptions.get(tag).map(|s| s.as_str())
    }
}

/// Find the byte index of the xtags `tag: description` separator: the
/// first `:` that is not part of a `::` hierarchy pair. `::` inside
/// tags is colon+colon; a lone `:` (with or without following space)
/// separates tag from description.
fn xtags_separator(line: &str) -> Option<usize> {
    let bytes = line.as_bytes();
    for (i, &b) in bytes.iter().enumerate() {
        if b != b':' {
            continue;
        }
        let prev_colon = i > 0 && bytes[i - 1] == b':';
        let next_colon = bytes.get(i + 1) == Some(&b':');
        if !prev_colon && !next_colon {
            return Some(i);
        }
    }
    None
}

/// Tag hierarchy separator.
pub const TAG_SEP: &str = "::";

/// True when `tag` equals `ancestor` or sits beneath it in the
/// `::` hierarchy (e.g. `use::webapp::foo` is under `use::webapp`).
pub fn is_subtag_of(tag: &str, ancestor: &str) -> bool {
    tag.strip_prefix(ancestor)
        .map(|rest| rest.starts_with(TAG_SEP))
        .unwrap_or(false)
}

/// Immediate parent tag (`a::b::c` → `a::b`), `None` for top-level.
pub fn parent_tag(tag: &str) -> Option<&str> {
    tag.rfind(TAG_SEP).map(|i| &tag[..i])
}

/// Top-level ancestor (`a::b::c` → `a`).
pub fn root_tag(tag: &str) -> &str {
    tag.split(TAG_SEP).next().unwrap_or(tag)
}

/// All ancestors of `tag`, nearest first (`a::b::c` → [`a::b`, `a`]).
pub fn ancestors(tag: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut cur = tag;
    while let Some(p) = parent_tag(cur) {
        out.push(p);
        cur = p;
    }
    out
}

/// Direct children of `tag` present in `tags` (`use` →
/// [`use::webapp`, `use::game`] when those exist).
pub fn children<'a>(tag: &str, tags: &'a BTreeSet<String>) -> Vec<&'a str> {
    let prefix = format!("{tag}{TAG_SEP}");
    tags.iter()
        .filter_map(|t| {
            t.strip_prefix(&prefix)
                .filter(|rest| !rest.contains(TAG_SEP))
                .map(|_| t.as_str())
        })
        .collect()
}

/// Substring search across tags and (optionally) their xtags
/// descriptions. Returns `(kind, key, score-ish)` rows: `kind` is
/// `"tag"` or `"package"`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchHit {
    /// `"tag"` when the tag/description matched, `"package"` when a
    /// package name matched.
    pub kind: &'static str,
    /// Tag name or package name.
    pub name: String,
    /// Matching description, when the hit came from xtags.
    pub description: Option<String>,
}

/// Case-insensitive substring search. Tag hits take precedence over
/// package hits in the returned ordering (tags first, then packages).
pub fn search(db: &DebtagsDb, xtags: Option<&Xtags>, query: &str) -> Vec<SearchHit> {
    let q = query.to_ascii_lowercase();
    let mut hits = Vec::new();
    for tag in db.all_tags() {
        let tag_l = tag.to_ascii_lowercase();
        let desc = xtags.and_then(|x| x.describe(&tag));
        let desc_l = desc.map(|d| d.to_ascii_lowercase());
        if tag_l.contains(&q) || desc_l.as_deref().is_some_and(|d| d.contains(&q)) {
            hits.push(SearchHit {
                kind: "tag",
                name: tag,
                description: desc.map(|s| s.to_string()),
            });
        }
    }
    for pkg in db.tags.keys() {
        if pkg.to_ascii_lowercase().contains(&q) {
            hits.push(SearchHit {
                kind: "package",
                name: pkg.clone(),
                description: None,
            });
        }
    }
    hits
}

#[cfg(test)]
mod tests {
    use super::*;

    const DB: &str = "# comment\nbash: shell interpreter implemented-in::c\n\
vim: editor text implemented-in::c\n\
gimp: graphics use::graphics::editor implemented-in::c++\n\
nano: editor text implemented-in::c\n\
firefox-esr: web browser use::web::browser implemented-in::c++\n";

    const XTAGS: &str = "# xtags\nuse::web::browser: Web browser applications\n\
implemented-in::c++: Written in C++\nuse::graphics::editor: Graphics editor\n";

    fn db() -> DebtagsDb {
        DebtagsDb::parse(DB).unwrap()
    }

    #[test]
    fn parses_entries() {
        let db = db();
        assert_eq!(db.len(), 5);
        assert!(db.tags["bash"].contains("shell"));
        assert!(db.tags["bash"].contains("implemented-in::c"));
    }

    #[test]
    fn rejects_bad_lines() {
        assert!(matches!(
            DebtagsDb::parse("no colon here"),
            Err(DbtError::BadLine(0, _))
        ));
        assert!(matches!(
            DebtagsDb::parse(": onlytags"),
            Err(DbtError::EmptyField(0, _)) | Err(DbtError::BadLine(0, _))
        ));
    }

    #[test]
    fn exact_and_subtag_match() {
        let db = db();
        // exact tag
        let editors = db.packages_with("editor", false);
        assert_eq!(editors, vec!["nano", "vim"]);
        // subtag-inclusive: use::graphics::editor is under use::graphics
        let graphics = db.packages_with("use::graphics", true);
        assert_eq!(graphics, vec!["gimp"]);
        // without subtag flag, use::graphics matches nothing
        assert!(db.packages_with("use::graphics", false).is_empty());
    }

    #[test]
    fn hierarchy_helpers() {
        assert_eq!(parent_tag("a::b::c"), Some("a::b"));
        assert_eq!(parent_tag("a"), None);
        assert_eq!(root_tag("a::b::c"), "a");
        assert_eq!(ancestors("a::b::c"), vec!["a::b", "a"]);
        assert!(is_subtag_of("a::b::c", "a::b"));
        assert!(is_subtag_of("a::b", "a"));
        assert!(!is_subtag_of("a::b", "a::b::c"));
        assert!(!is_subtag_of("ab::c", "a")); // no false prefix match
    }

    #[test]
    fn children_listing() {
        let tags: BTreeSet<String> = ["use::web", "use::web::browser", "use::game"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let kids = children("use", &tags);
        assert_eq!(kids, vec!["use::game", "use::web"]);
    }

    #[test]
    fn xtags_parse_and_describe() {
        let xt = Xtags::parse(XTAGS).unwrap();
        assert_eq!(xt.describe("implemented-in::c++"), Some("Written in C++"));
        assert!(xt.describe("nope").is_none());
    }

    #[test]
    fn search_finds_tags_and_packages() {
        let db = db();
        let xt = Xtags::parse(XTAGS).unwrap();
        let hits = search(&db, Some(&xt), "browser");
        assert!(hits
            .iter()
            .any(|h| h.kind == "tag" && h.name == "use::web::browser"));
        // package-name hit needs the query in the package name
        let hits_pkg = search(&db, Some(&xt), "firefox");
        assert!(hits_pkg
            .iter()
            .any(|h| h.kind == "package" && h.name == "firefox-esr"));
        // description match
        let hits2 = search(&db, Some(&xt), "graphics editor");
        assert!(hits2.iter().any(|h| h.name == "use::graphics::editor"));
    }

    #[test]
    fn render_roundtrip() {
        let db = db();
        let text = db.render();
        let db2 = DebtagsDb::parse(&text).unwrap();
        assert_eq!(db2.len(), db.len());
        for (pkg, tags) in &db.tags {
            assert_eq!(&db2.tags[pkg], tags);
        }
    }

    #[test]
    fn all_tags_dedupes() {
        let db = db();
        let tags = db.all_tags();
        assert!(tags.contains("implemented-in::c"));
        assert!(tags.contains("use::web::browser"));
    }

    #[test]
    fn patch_application_adds_and_removes_tags_aaa() {
        // Arrange
        let mut db = db();
        let patch = "# vendor override\nvim: +role::program, -editor\nhelix: +use::editing, +implemented-in::rust\n";

        // Act
        let ops = parse_tag_patch(patch).expect("valid patch");
        db.apply_patch(&ops);

        // Assert
        assert_eq!(db.packages_with("editor", false), vec!["nano"]);
        assert!(db
            .packages_with("role::program", false)
            .contains(&"vim".to_string()));
        assert_eq!(
            db.packages_with("implemented-in::rust", false),
            vec!["helix"]
        );
    }

    #[test]
    fn patch_parser_rejects_unprefixed_delta_aaa() {
        // Arrange
        let bad = "vim: missing-plus-or-minus\n";

        // Act & Assert
        assert!(matches!(parse_tag_patch(bad), Err(DbtError::BadLine(0, _))));
    }

    #[test]
    fn rollup_counts_aggregate_unique_packages_per_facet_aaa() {
        // Arrange
        let mut db = DebtagsDb::default();
        let ops =
            parse_tag_patch("a: +use::web::browser, +use::web::client\nb: +use::web::server\n")
                .unwrap();
        db.apply_patch(&ops);

        // Act
        let counts = db.rollup_counts(Some("use"));

        // Assert
        assert_eq!(counts.get("use"), Some(&2));
        assert_eq!(counts.get("use::web"), Some(&2));
        assert_eq!(counts.get("use::web::browser"), Some(&1));
        assert_eq!(counts.get("use::web::server"), Some(&1));
    }
}
