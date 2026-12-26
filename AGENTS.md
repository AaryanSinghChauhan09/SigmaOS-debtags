# AGENTS.md — SigmaOS-debtags

## Build & Test

```sh
cargo build
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

## Rules

- No unsafe code (`#![forbid(unsafe_code)]`).
- No hardcoded secrets — env vars or secret manager only.
- GPL-3.0-or-later. SigmaOS identity only; no upstream project references.
- Single `main` branch; feature branches only for work needing tests.
- Tests follow AAA pattern.
- Component manifest: `COMPONENT.toml`. Interconnect: `tools-sigmaos.sh`.
- NO DEMO & NO STUB — real working code only.

## Component notes

- `debtags`-compatible tag store: `package: tag tag ...` stanza parser
  (`/var/lib/debtags/debtags`), `xtags` description file
  (`tag: description`), `::` tag hierarchy (`parent_tag`, `ancestors`,
  `children`, `is_subtag_of`, `root_tag`), `packages_with` exact +
  subtag-inclusive lookup, `all_tags`, canonical `render` round-trip,
  case-insensitive `search` over tags/descriptions/package names.
- CLI: `tag ls [PREFIX]`, `tag show TAG` (`--no-subtags`), `search`,
  `dump`, `stats`; `--debtags`/`--xtags` file overrides.

## Repository Skill

- Read `.agents/skills/sigmaos-debtags-maintenance/SKILL.md` before changing code, tests, manifests, or documentation.
- Also load `~/.agents/skills/sigmaos-universal-component-maintenance/SKILL.md` (universal rules for all SigmaOS repos).
- Also load `~/.agents/skills/sigmaos-engineering-principles-extended/SKILL.md` (domain-specific rules).
- Also load `.agents/skills/sigmaos-debian-mint-parity/SKILL.md`, `.agents/skills/sigmaos-testing-and-verification/SKILL.md`, and `.agents/skills/sigmaos-docs-wiki-and-security/SKILL.md`.

## Debian / Mint Track (Stability & Packaging)

- [ ] Signed .deb publish into trixie-sigmaos via SigmaOS-pkgs-deb/scripts/publish-deb.sh
- [ ] Installed-system verification on clean trixie: apt install sigmaos-debtags
- [ ] Output byte-identical to Debian reference implementation on trixie

Maintenance & R&D (Debian-like stability):

- Track Debian stable releases and backport safe semantics compatible with SigmaOS identity.
- Maintain a compatibility matrix: every flag/option vs. Debian reference behavior.
- Regression watch: run differential tests on every Debian point release in CI; record results in wiki/Regression-matrix.md.
