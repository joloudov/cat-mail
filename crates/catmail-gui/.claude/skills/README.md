# Vendored nsh skills

Copied unmodified from <https://github.com/longbridge/nsh/tree/v0.10.1/skills>
at the release `v0.10.1` (commit `b799cb02bf7b01ffec81b2d2df6b42fee56f9b74`), the version
the workspace `Cargo.toml` uses:

- `nsh-design-guides`: the Design Guides, for any change to a screen, layout, spacing,
  color, component, interaction state or interface copy.
- `nsh`: the Coding Guides, Rust components, reactivity and testing.

catmail-gui is a Rust app that uses nsh as a library, with a `main` of its own that calls
`run_app` (`src/shell/`): it has no `nsh.json` and isn't built with the `nsh` CLI, so the
parts of `nsh` about TSX, `nsh init`, packaging and updates don't apply.

Copyright 2026 Longbridge, licensed under the Apache License 2.0
([LICENSE-APACHE](LICENSE-APACHE)).

To update, replace both directories with the upstream versions at the release (or
commit) the workspace uses, and record its tag and commit here.
