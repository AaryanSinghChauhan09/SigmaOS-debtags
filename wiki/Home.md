# SigmaOS-debtags

debtags(1)-compatible package tag database

**Status:** Implemented · stability `beta` · rust · GPL-3.0-or-later

## Component Contract

- **Provides:** `debtags`, `sigmaos-debtags`
- **Depends on:** none declared
- **Test evidence:** `12 unit tests + 4 AAA CLI integration tests (patch/vendor overlay application, tag hierarchy rollups); cargo test, fmt, clippy -D warnings green; tests/build-deb.sh PASS`
- **Next milestone:** Integrate debtags facet queries with SigmaOS-apt-cache and SigmaOS-software-manager

## Overview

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

## Packaging

`scripts/build-deb.sh` builds the binary with cargo and packs it as
`{pkg}_<ver>_<arch>.deb` via `dpkg-deb` for the SigmaOS Debian overlay
(`SigmaOS-pkgs-deb`, suite `trixie-sigmaos`). The binary
installs as `/usr/bin/{pkg}` — never the upstream archive name — so
it cannot collide with the corresponding Debian package.
`tests/build-deb.sh` verifies the package. Flags: `--debug`,
`--output=DIR`, `--version=VER` (default `0.1.0-1` from `Cargo.toml`).

## What's next

- Declared next milestone: Integrate debtags facet queries with SigmaOS-apt-cache and SigmaOS-software-manager
- Harden edge cases, extend differential tests against the reference behavior, and wire the component into the ISO image / dependent suites.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

## See Also

## Links

- [Repository](https://github.com/AaryanSinghChauhan09/SigmaOS-debtags)
- [README](../README.md) · [AGENTS](../AGENTS.md) · [COMPONENT.toml](../COMPONENT.toml)
- [SigmaOS Fleet Registry](https://github.com/AaryanSinghChauhan09/SigmaOS)
- [SigmaOS Documentation](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki)
