# SigmaOS-debtags

`debtags`-compatible package tag database for the SigmaOS
Debian-compat layer. Parses the debtags store (`pkg: tag tag ...`)
with `::`-hierarchical tags plus the `xtags` description file, and
provides hierarchy-aware queries: tag listing, package lookup with
subtag rollup, and substring search.

Category: system
Kind: command
Language: Rust

## Usage

```sh
debtags tag ls                  # all tags
debtags tag ls use::web         # tags under a prefix
debtags tag show implemented-in::rust
debtags tag show --no-subtags editor
debtags search browser
debtags stats
```

## Build & Test

```sh
cargo build
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```
