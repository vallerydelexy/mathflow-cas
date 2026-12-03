# Rename plan: `study-calc` → `mathflow-cas`

Status: **planned, not started.** Nothing has been renamed. This document exists so
the decision can be taken later without rediscovering the steps.

The GitHub repository is already named `mathflow-cas`; the product, crates and docs
still say `study-calc`. Until this lands, repo name and project name disagree.

## Decide first (two questions)

1. **Crate prefix.** `mathflow-cas-value` reads long in every `use` line
   (`use mathflow_cas_value::Number`). `mathflow-value` is shorter and still unique.
2. **Binary name.** `mathflow-cas` (matches the repo) or `mathflow` (matches the
   prefix). Whichever is chosen goes in the console prompt, `--help`, and the
   window title later.

Both naming families are **free on crates.io** (checked 2026-12-03):
`mathflow`, `mathflow-cas`, `mathflow-value`, `mathflow-parse`, `mathflow-eval`,
`mathflow-cas-value`, `mathflow-cas-parse`, `mathflow-graph`, `mathflow-giac`,
`mathflow-keypad`, `mathflow-tns`, `mathflow-ui`.

## Why now rather than later

- **Nothing is published yet.** After a `cargo publish`, a crate name is permanent;
  a rename becomes "publish a new crate and deprecate the old one". Today it is a
  directory rename.
- Every new file added before the rename (`tn-keypad`, `tn-tns`, `tn-ui`) carries
  the old names, so the diff grows with time.
- Nothing outside this repository refers to the names: no dependency, no CI, no
  badge, no published docs.

## Steps, in order (each step leaves the tree compiling)

1. **Rename the directories** with `git mv` so history follows the files:
   ```sh
   for part in value parse cas giac eval graph stats keypad tns ui app; do
     git mv "crates/study-calc-$part" "crates/mathflow-$part"
   done
   ```
   `Cargo.toml`'s `members = ["crates/*"]` needs no change.

2. **Manifests.** In each `crates/mathflow-*/Cargo.toml`: the `[package] name`, and
   in the root `Cargo.toml` the `[workspace.dependencies]` keys and their
   `path =`. The `description` strings mention "study-calc" too.

3. **Rust identifiers.** `use study_calc_value::…` becomes `use mathflow_value::…`
   (hyphens become underscores). A single mechanical pass, then a review of the
   diff:
   ```sh
   grep -rl 'study_calc_' crates | xargs sed -i 's/study_calc_/mathflow_/g'
   grep -rl 'study-calc' crates | xargs sed -i 's/study-calc/mathflow/g'
   ```

4. **Binary.** `crates/mathflow-app/Cargo.toml`'s `[[bin]] name`, the `HELP`
   text in `src/main.rs`, and the doc-comment usage examples that show
   `study-calc "1/3+1/6"`.

5. **Docs.** `README.md` (title, tagline, crate table, the fixture example, the
   "Try the UI spike" block), `PLAN.md` (decisions line, the `## Naming` section
   becomes a record of the rename, the crate tree, `## Publishing`'s name list and
   its verification date), `docs/spec/*.md` where the binary is named, and
   `LICENSE-MIT`'s "the study-calc contributors".

6. **Verify.**
   ```sh
   cargo fmt --check && cargo clippy --all-targets && cargo test
   ./target/debug/mathflow "1/3+1/6" "factor(x^2-1)" "∫(x^2,x,0,1)"
   ```
   Expected: `1/2`, `(x - 1) * (x + 1)`, `1/3`, with the same 209 fixtures green.

7. **Commit and push** to both remotes (`fork` = vallerydelexy/mathflow-cas,
   `origin` = swcs-tech/mathflow-cas once write access is granted). One commit,
   message `refactor: rename study-calc to mathflow` — the history stays readable
   and `git log --follow` still works per file.

## Risks and how to handle them

| Risk | Handling |
| --- | --- |
| A crates.io name is taken by the time we rename | check again immediately before step 3; if a single name clashes, fix that one crate rather than the family |
| Blind `sed` rewrites prose into nonsense ("the mathflow binary" is fine, "mathflow s fixture" is not) | after step 3, review `git diff` for prose lines; the mechanical pass is only trusted for identifiers and crate names |
| External links to old file paths break | acceptable: nothing public depends on them yet |
| The NSH app id is baked at the first build | set it to `com.<domain>.mathflowcas` at P6, after this rename |
| Docs and code drift apart if the rename is done half-way | do it in one commit; a second commit only for prose fixes if the review finds any |

## What does **not** change

- The plan's content, phases and acceptance criteria.
- The `.tns` format, the golden fixtures' data, settings names, or the device's
  terminology (which is TI's, not ours).
- Git history: no rewriting. Old commits keep the old paths.

## Cost

About 30 minutes of mechanical work plus a review pass; the test suite is the
safety net, and it covers every crate the rename touches.
