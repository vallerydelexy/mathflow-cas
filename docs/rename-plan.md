# Rename plan: `study-calc` → `mathflow-cas`

Status: **planned, decisions locked, not started.** Nothing has been renamed yet.
The GitHub repository is already `mathflow-cas`.

## Decisions

| | Chosen | Note |
| --- | --- | --- |
| Crate prefix | **`mathflow-cas-`** | `mathflow_cas_value::Number` — longer, but unambiguous, and it matches the repo name |
| Binary | **`mathflow-cas`** | a command name cannot contain a space, so "mathflow cas" ships as `mathflow-cas` (`mathflow-cas.exe` on Windows) |
| Workspace package name | `mathflow-cas-workspace` | the root `Cargo.toml` is not published; the name only shows in `cargo` output |
| NSH app id (P6) | `com.<domain>.mathflowcas` | set at the first UI build; NSH bakes it in |

All crate names are **free on crates.io** — checked 2026-12-03:
`mathflow-cas`, `mathflow-cas-value`, `-parse`, `-eval`, `-cas`, `-giac`, `-graph`,
`-stats`, `-keypad`, `-tns`, `-ui`, `-app`.

## The new names

| Now | After |
| --- | --- |
| `crates/study-calc-value` | `crates/mathflow-cas-value` |
| `crates/study-calc-parse` | `crates/mathflow-cas-parse` |
| `crates/study-calc-cas` | `crates/mathflow-cas-cas` |
| `crates/study-calc-giac` | `crates/mathflow-cas-giac` |
| `crates/study-calc-eval` | `crates/mathflow-cas-eval` |
| `crates/study-calc-graph` | `crates/mathflow-cas-graph` |
| `crates/study-calc-stats` (planned) | `crates/mathflow-cas-stats` |
| `crates/study-calc-keypad` (planned) | `crates/mathflow-cas-keypad` |
| `crates/study-calc-tns` (planned) | `crates/mathflow-cas-tns` |
| `crates/study-calc-ui` (planned) | `crates/mathflow-cas-ui` |
| `crates/study-calc-app` | `crates/mathflow-cas-app` |
| binary `study-calc` | binary `mathflow-cas` |
| `use study_calc_value::Number` | `use mathflow_cas_value::Number` |

`mathflow-cas-cas` looks odd in the list but is the honest name: the crate *is* the
CAS boundary of mathflow-cas. If that duplication ever grates, `mathflow-cas-trait`
is the alternative — a one-line manifest change, not a plan change.

## Steps, in order (each leaves the tree compiling and testing green)

1. **Rename directories**, so git follows the files:
   ```sh
   for part in value parse cas giac eval graph app; do
     git mv "crates/study-calc-$part" "crates/mathflow-cas-$part"
   done
   ```
   `members = ["crates/*"]` needs no change.

2. **Root manifest.** `[workspace.dependencies]`: every key
   `study-calc-x = { path = "crates/study-calc-x", … }` becomes
   `mathflow-cas-x = { path = "crates/mathflow-cas-x", … }`. Optionally add
   `[workspace.package] name`-style metadata; `[package] name` in the root is not
   required.

3. **Crate manifests.** `[package] name`, the `readme` paths (unchanged), and each
   crate's `description` (they say "study-calc"). Dependencies written as
   `study-calc-eval = { workspace = true }` become `mathflow-cas-eval = …`.

4. **Rust identifiers**, one mechanical pass, then review:
   ```sh
   grep -rl 'study_calc_' crates | xargs sed -i 's/study_calc_/mathflow_cas_/g'
   ```
   This turns `study_calc_value` into `mathflow_cas_value` and leaves everything
   else alone.

5. **Strings and paths**, second pass — these are crate names in messages, doc
   comments and `HELP` text:
   ```sh
   grep -rl 'study-calc' crates | xargs sed -i 's/study-calc/mathflow-cas/g'
   ```

6. **Binary.** In `crates/mathflow-cas-app/Cargo.toml`: `[[bin]] name =
   "mathflow-cas"`. Then the `HELP` constant and the doc-comment usage examples
   (`study-calc "1/3+1/6"` → `mathflow-cas "1/3+1/6"`), and the test file names are
   unaffected.

7. **Docs.** `README.md` (title, tagline, crate table, fixture example, spike
   section), `PLAN.md` (decisions line, the `## Naming` section, the crate tree, the
   `## Publishing` name list and its verification date), `docs/spec/*.md` wherever
   the binary is named, and `LICENSE-MIT`'s "the study-calc contributors" line.
   `docs/rename-plan.md` (this file) then records that it happened and when.

8. **Verify.**
   ```sh
   cargo fmt --check
   cargo clippy --all-targets
   cargo test                       # 209 fixtures, 87 tests
   cargo tree -p mathflow-cas-app    # every package name is the new one
   ./target/debug/mathflow-cas "1/3+1/6" "factor(x^2-1)" "∫(x^2,x,0,1)"
   ```
   Expected: `1/2`, `(x - 1) * (x + 1)`, `1/3`, and `--help` shows `mathflow-cas`.

9. **Commit and push** to both remotes in one commit,
   `refactor: rename study-calc to mathflow-cas`. Then `git push fork main` and, once
   write access to the organisation repo is granted, `git push origin main`.

## Risks and their handling

| Risk | Handling |
| --- | --- |
| A crates.io name is taken by the time we act | re-check the twelve names immediately before step 3; if one clashes, rename that crate only |
| `sed` mangles prose ("the mathflow-cas s fixture") | the mechanical pass is trusted for identifiers; prose is reviewed in the diff by eye — that is step 5's whole purpose |
| `mathflow-cas-cas` reads badly in `cargo` output | accepted for now; the alternative name is noted above |
| identifiers grow and some lines reformat | expected; `cargo fmt` runs before the commit, so the diff shows only what changed |
| old GitHub links to `crates/study-calc-*` break | accepted: nothing public depends on those paths yet |
| a half-finished rename confuses the plan's own instructions | one commit for the rename, a second only if the prose review finds something |
| the NSH app id bakes at first build | it is set to `com.<domain>.mathflowcas` at P6, after this rename |

## What does not change

- Phases, acceptance criteria and the golden fixture data.
- Settings names, the `.tns` format, and TI's own terminology (the device is not ours
  to rename).
- Git history: no rewriting; old commits keep the old paths, and `git log --follow`
  tracks each file through the move.

## Cost

About thirty minutes of mechanical work plus a review pass. The test suite covers
every crate the rename touches, which is what makes it safe to do in one go.
