# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Rule 128 (no-cross-part-self, Error): outside `hosts/`, `rules/` and `flake.nix`, a flake part may not read another part's data through `self` — any `self.<attr>` but `self.modules.*`, and `"${self}/..."` path interpolation. Walks the AST (`self` as a select's base or inside an interpolation), so `{ self, ... }` parameters, `inherit self;` and `x.self` aren't flagged. Rules 117/118 only see option reads and writes, which let such reads through
- Rule 129 (no-cross-part-module-wiring, Error, project-level): a part may not wire in `self.modules.<type>.<name>` that another top-level directory defines; each part exposes its modules through its own aggregators, imported from `hosts/`. Definitions are found through nested attrsets (`flake.modules = { nixos.ssh = ...; }`, `config.flake.modules...`). Exempt: `hosts/`, `flake.nix`, and modules defined by a file at the repository root (shared foundation)

### Fixed

- Rule 121 (flakes-options-in-default-or-hosts-option): `config`/`options` only count where they start an attribute path, so a nested attribute of that name (home-manager's `wayland.windowManager.sway.config.output = …` in a host's `sway-option.nix`) is no longer taken for a top-level `config.output` namespace
- Rules 117/118 no longer read `config.<name>` inside a file name (`xdg.configFile."app/config.yaml"`, `"config.json"`) as a namespace
- Rules 117/118 accept the module system's own `config.lib` (e.g. `config.lib.stylix.colors`)
- Rule 112 no longer flags envsubst placeholders (`"$SEARX_SECRET_KEY"`) as secrets
- Per-rule integration tests compile again (`lint_file` takes the file path)
- Integration tests use the binary's own registry instead of a hand-kept copy that had drifted
- `nix fmt` works: the flake defines a formatter (`nixfmt-tree`), which CI's `nix fmt --check` needed

### Removed

- Rule 122 (flakes-duplicate-options-across-siblings): never registered, and its advice (consolidate into a parent `default.nix`) contradicted rule 127

### Changed

- Rules 117/118 share one list of built-in namespaces (`builtin_namespaces.rs`)
- Code formatted with `cargo fmt` and Nix files with `nix fmt`; clippy and compiler warnings fixed
- Updated all workspace dependencies to latest compatible versions (clap 4.6.3, regex 1.13.1, syn 2.0.119, proc-macro2 1.0.107)
- Pinned Rust toolchain to `stable` channel (was previously pinned to 1.85)
- Replaced `lazy_static` with `std::sync::LazyLock` in `nix-lint-macros` and `nix-lint-rules` crates
- Precompiled regex patterns in `no_secrets.rs` into `LazyLock` for improved performance and ReDoS mitigation
- Removed `module_name_repetitions` clippy allow from `nix-lint-rules/src/lib.rs`
- Fixed unsafe array indexing in `nix-lint-core/src/lib.rs` (replaced `errors[0]` with `errors.first()`)
- Removed `missing_errors_doc` and `missing_panics_doc` workspace-level clippy allows
- Removed `clippy::collapsible_if` allows from `nix-lint/src/main.rs` and `nix-lint-rules/src/lib.rs`
- Removed `#![allow(dead_code)]` from all 20 test modules in `nix-lint-rules/src/` rule files
- Pinned all GitHub Actions to SHA references for supply-chain security
- Added `nix fmt --check` step to CI workflow
- Added macOS runner to CI matrix
