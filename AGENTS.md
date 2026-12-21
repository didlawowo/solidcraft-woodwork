# Woodwork: instructions for agents

A plugin for SolidCraft (Rust compiled to one WebAssembly component) that turns it into a
woodworking tool: parametric cabinets, materials, joinery and cut lists. Hard rules, build and
test, the docs index and the skill router. Humans: `CONTRIBUTING.md`.

Woodwork targets the latest SolidCraft release (the minimum is in `README.md`'s version table).
`README.md` is the short user description, `docs/usage.md` how to use each function, `PLAN.md`
the roadmap.

## Start here
Work only on an issue labelled `accepted` (the maintainer decides first). Claim it before working on it: comment `/claim`, check that the bot assigned you (or, if GitHub refused the
assignment, replied "Claimed by" and labelled it `in progress`), and
don't work on an issue someone else holds (`.agents/skills/woodwork-contributing/SKILL.md`).
One issue, one branch, one PR into `develop`. PRs are squash-merged into `develop`; `main` only
takes `develop` at a release, and release tags are on `main`.

## Hard rules (what enforces each)
- PRs go into `develop`, never `main`; one PR per issue, no stacked chains: PR checks
  (`.github/workflows/pr-checks.yml`).
- The PR body has `Closes #N` (or `Fixes`, `Part of`, `Refs`) or `No issue: <reason>`, and a
  picture before and one after (or one and `No before: <reason>`, or `No picture: <reason>`)
  when it touches `plugin.json` or `src/`: PR checks.
- PR title: `Area: what the user now gets`, plain words, no issue number (the merge adds it),
  no `feat:`/`fix:`: review, CodeRabbit's title check.
- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `python build.py` pass:
  CI (`.github/workflows/build.yml`; a PR that changes only files the build doesn't read, listed
  in its `changes` job, skips it).
- Every fix and every function has a test that fails without it (unit test in the module's
  `tests.rs`, a case in the area's existing `tests/test_<function>.py` when it shows in real
  geometry, never a file per bug): `.agents/skills/woodwork-tests/SKILL.md`, CodeRabbit's
  "Test for the change".
- A change a user sees updates `docs/usage.md` in the same PR (and `README.md`'s list for a new
  function); the area's `docs/dev/*.md` too: CodeRabbit's "Docs updated".
- The manifest stays within what the app's dialog can draw, packed under 128 KiB, every help link
  to a real heading: `tests/test_manifest.py` (`docs/dev/plugin-platform.md`).
- Every length sent to the app carries its unit (`"582 mm"`); a bare number is read in the
  design's unit. Only `occurrence.move`'s `translate` and a joint's `point` take plain mm: review.
- Never crash: no `unwrap`, `expect` or `panic` in `src/` outside tests; return an `Err` with a
  message naming the fix: review, CodeRabbit.
- No new dependencies (only `serde_json` and `wit-bindgen`); no abstractions for one use. A
  deliberate shortcut gets a `ponytail:` comment naming its limit: review.
- Old cabinets keep working: a change that gives a remembered key another meaning, or splits or
  renames one, adds one `edit::migrate` step with a fixture of a cabinet from the last release; the
  chain's length is `edit::SPEC`, so the two cannot drift apart. A step drops a key the new
  release removed, and for a key whose default changed it keeps the old value and the old default
  (`_defaults`), so a cabinet that took the old default still follows the settings. An absent new
  key keeps meaning the old behaviour. Scripts may still need changes between releases.
- Other remembered state (worktops, bases, panels): no migration unless its issue asks; a design
  may need that part made again.
- Versions and releases are the maintainer's: never bump a version in a PR.
- No local paths, personal names or emails in code, docs, tests, commits or posts (the one exception: a
  GitHub noreply address in a `Co-authored-by` trailer): review.
- Don't merge or label your own PR, and don't push to `develop` or `main`.
- Every skill folder has a `SKILL.md` with `name` and `description`, routed below: PR checks.

## Done
You own the PR until it is green, then stop. Done is: `python build.py`, fmt and clippy green;
PR checks green; CodeRabbit's findings about crashes, wrong results, data loss or security fixed; the body has the issue line and the picture
line; `docs/usage.md` updated for a visible change. Report it as "open, not merged".

## Design rules
- **Cabinets are parametric.** Sizes are design parameters `<Prefix>_width` etc.
  (`kit::prefix`); every panel and hole is an expression over them. Numbers in the builders only
  validate input. Counts (shelves, doors, drawers) are fixed at build.
- **A cabinet is a component**, made inside the active component, which is restored afterwards.
  **A moving part is a sub-component with a joint** (doors revolute, drawers slider); a part can
  hang on another moving part (a corner cabinet's second door on the first).
- **A hole is a cylinder cut, never `solid.hole`** (`solid.hole` loses its face when the history
  rebuilds in a big design). `fittings::hole` makes it a body; `Kit::finish` cuts a board's holes
  in one `solid.combine`. `tests/test_kitchen.py` guards this.
- **Body names are the data model.** `<Cabinet> <Part>`; a cabinet is found by its
  `<Cabinet> Side L`, the longest matching name owns a body. Never give another part the suffix
  ` Side L`. `kit::free_name` keeps names unique.
- **Geometry:** X width, Y depth with the front at -Y, Z up. A cabinet is centred on its
  component origin and stands on Z = 0.
- Cabinet-level features go into one history folder (`timeline.group`).
- A new function goes into `examples/kitchen.py` in the same branch (rerun it; redraw the banner
  with `python docs/banner.py` when the cabinets look different).
- Hardware numbers are common practice (32 mm system, 35 mm cups...), not a maker's sheet.

## Build and test
    python build.py            # cargo test, wasm build, package in dist/, end-to-end tests
    python build.py corner     # the same, only end-to-end tests named like that
    cargo fmt --check
    cargo clippy --all-targets -- -D warnings

Needs Rust with `wasm32-unknown-unknown`, `wasm-tools`, Python 3 and `solidcraft-cli`
(`SOLIDCRAFT_CLI` if not on PATH). Details: `.agents/skills/woodwork-tests/SKILL.md`.

## Docs index
Read only the `docs/dev` file for the area you change; update it in the same PR.
- Plugin manifest, dialogs, conditions, hooks, preview, selection, run limits (256 commands
  and 30 s, job entries excepted; 128 KiB manifest), storage (Woodwork settings only): `docs/dev/plugin-platform.md`
- Settings, Apply settings, Edit: `docs/dev/settings.md`
- Box cabinet (fronts, drawers, hinges, joinery, plinth, wall mount; what a cabinet
  remembers): `docs/dev/cabinet.md`
- Corner cabinets: `docs/dev/corner.md`; End panel and filler: `docs/dev/panel.md`
- Base, bolts, screws: `docs/dev/base.md`; Worktop: `docs/dev/worktop.md`
- Cut list, nesting, PDF, DXF, cost: `docs/dev/cutlist.md`; Shop drawings: `docs/dev/drawing.md`
- Place along a line: `docs/dev/line.md`
- Every source file: `docs/dev/layout.md`
- The running app over MCP: `docs/dev/running-app.md`
- Other known limits: `docs/dev/known-limits.md`

## Skills: read the one for your task
Skills live in `.agents/skills/` (`.claude/skills` is a symlink to it; on Windows set
`git config core.symlinks true`).

| Skill | When |
|---|---|
| `.agents/skills/woodwork-contributing/SKILL.md` | claiming an issue, the branch, every PR's rules |
| `.agents/skills/woodwork-issues/SKILL.md` | writing or rewriting an issue |
| `.agents/skills/woodwork-screenshots/SKILL.md` | the PR's before and after pictures: render, upload, link |
| `.agents/skills/woodwork-review-loop/SKILL.md` | after a push: CI, CodeRabbit, review |
| `.agents/skills/woodwork-tests/SKILL.md` | writing or running tests |
| `.agents/skills/woodwork-takeover/SKILL.md` | finishing someone else's PR |

## Écarts assumés
This repository is a fork of an outside project: it keeps the upstream layout, build and
workflows so that upstream fixes merge without conflicts.

- `taskfile-noms` : the Taskfile only holds the fork's release tasks; build and checks stay upstream's (python build.py, cargo fmt --check, cargo clippy: see Build and test).
- `docs-architecture` : `docs/dev/layout.md` describes every source file and `docs/dev/*.md` each area; a `docs/architecture.md` would duplicate them.
- `racine-fichiers` : `plugin.json` — the manifest SolidCraft reads at the package root.
- `racine-fichiers` : `solidcraft-workshop.json` — the Workshop listing, kept in step with the manifest by build.py.
- `racine-fichiers` : `build.py` — the upstream build entry point, called by CI and the docs.
- `racine-fichiers` : `.coderabbit.yaml` — read at the root by CodeRabbit.
- `racine-fichiers` : `PLAN.md`, `ROADMAP.md` — upstream planning files: the README links the roadmap, this file cites the plan.
- `racine-parasite` : `.claude/` — kept from upstream: its skills entry is a one-line pointer to the shared skills folder, committed as a plain file, not a symlink.
- `pre-commit` : upstream has no pre-commit; formatting, lint and tests run in `python build.py` and the PR checks.
- `socle-securite` : the fork is not in the shared repository catalogue, so the shared security files are not synced here.
