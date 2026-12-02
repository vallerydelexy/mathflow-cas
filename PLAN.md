# study-calc — a TI-Nspire CX II CAS work-alike

*TI-Nspire is a trademark of Texas Instruments. This project is an independent
work-alike that reads and writes `.tns` documents; it is not affiliated with TI
and ships none of TI's software, fonts or artwork.*

Target: same *functionality* as a TI-Nspire CX II CAS. UI is a normal desktop
app built with NSH, not a device skin, but the key matrix, entry grammar, modes
and app behaviour must match the device.

Decisions locked: **product `study-calc`**, crates `study-calc-*` (engine crates
published, verified free on crates.io) · Rust workspace · **UI: NSH 0.8** (chosen from the four-way
spike; Slint, egui and Exact rejected — see `ui-spike/README.md` and
`ui-spike/BENCH.md`) · Giac as CAS backend · engine + tests first, UI after ·
`.tns` document compatibility required · **v1 scope = Calculator app + Graphs app
only** (no Geometry / Spreadsheet / Data&Statistics / Notes / DataQuest /
Lua / Python / Text) · real CX II CAS Student Software allowed as a dev-time
oracle.

## Verified environment facts

| Fact | Evidence |
| --- | --- |
| Rust 1.99.1 (toolchains `stable`, `nightly`, `1.99.1`), host `x86_64-pc-windows-msvc`, MSVC toolchain present | `rustc -vV`, `rustup toolchain list`, clean `cargo build` |
| Slint 1.19, egui/eframe 0.38, NSH 0.8 and Exact (expo/exact) all build and run here; the same graph app exists in each (`ui-spike/`) | 225 / 327 / 599 crates; 47 / 24 / 86 MB debug binaries; Exact needs Bun 1.4.5 + a 594 MB checkout |
| NSH 0.8 app in Rust: 42.5 MB release binary, 599 crates, 0 % idle CPU, 50 MB working set, ~4.4 ms per redraw | `ui-spike/BENCH.md` |
| Xcas 1.9.0 installed via winget to `C:\xcas` (not on PATH) | `winget list` |
| `giacrs` 0.1.3 (crates.io) links a *system* libgiac — Arch/Linux oriented | crate README |
| `.tns` = TI zip container, entries DES-encrypted with 3 published keys, content = `Document.xml` + `ProblemN.xml` (+ Lua/Python in CDATA) | `luna-nspire` 2.1.0 source (`src/des.rs`, `src/zip_writer.rs`) |
| `luna-nspire` writes byte-identical `.tns` (Lua/Python/Notes/XML), no reader | crate README |
| Oracle: TI-Nspire CX CAS Student Software **5.4.0.259** trial installed (30 days, no licence number), CX II CAS handheld type available | `C:\Program Files\TI Education\…`, activation wizard |
| Optional fidelity oracle beyond that: TI-Nspire CX CAS Student Software 6.3 via winget (needs a licence number from hardware) | `winget search` |

## Naming (decided)

Product **study-calc**; crates **`study-calc-<part>`**; binary `study-calc`; NSH app
id `com.<yourdomain>.studycalc` (set it once the domain exists — NSH bakes it into
the Windows app id, changing it later forces a cold rebuild and leaves the old app
installed).

- Imports read `study_calc_value::Number`, `study_calc_graph::Window`. Long, but
  explicit, and it survives anyone else's `value`/`graph` crate.
- All 12 names were checked against crates.io on 2026-12-02 and every one is free
  (`study-calc`, `-value`, `-parse`, `-cas`, `-giac`, `-eval`, `-graph`, `-stats`,
  `-keypad`, `-tns`, `-ui`, `-app`).
- **TI** and **Nspire** stay out of every name, the exe, the app id and the window
  title. Compatibility is stated in prose in the README. No TI fonts, artwork or
  skin, ever.

## Publishing (engine crates)

`study-calc-ui` and `study-calc-app` are `publish = false` (they are the app, not a
library); the nine engine crates are meant for crates.io.

- Licence: `MIT OR Apache-2.0` on every crate, `LICENSE-MIT` + `LICENSE-APACHE` at
  the workspace root, `license.workspace = true`.
- Each crate gets its own `README.md` (crates.io shows it), `description`,
  `keywords`, `categories`, `repository`, `docs.rs` metadata, and `#![deny(missing_docs)]`
  on public items — these are libraries with a promise, not internal helpers.
- MSRV: Rust **1.99.1**, stated as `rust-version` in each manifest and tested in CI;
  raised only in a minor version with a note.
- Semver: everything starts at `0.1.0` and moves in lockstep while the engine is
  young (`[workspace.package] version`). A breaking change bumps the minor, not the
  patch. Nothing is published until `study-calc-value`, `-parse` and `-eval` have a
  corpus worth standing behind.
- `cargo publish --dry-run` per crate in CI from P1 onward, so the day we actually
  publish is not the day we discover the missing README.

## Architecture

```
crates/
  study-calc-value/   numbers: 14-digit float, exact int/rational/complex, units, formatting, modes
  study-calc-parse/   lexer + parser: TI precedence, implicit multiplication, 2D templates
  study-calc-cas/     `Cas` trait: simplify expand factor solve diff integrate lim sum prod matrix
  study-calc-giac/    Cas impl over one `giac.exe` call per command
  study-calc-eval/    evaluated function library, dispatch, settings, variable store
  study-calc-graph/   window math, sampling, trace/analysis, regression (pure, no drawing)
  study-calc-stats/   lists, spreadsheets, distributions, regressions
  study-calc-keypad/  key matrix -> actions state machine (fully headless, testable)
  study-calc-tns/     .tns read (zip + DES) and write (via luna-nspire), XML app payloads
  study-calc-ui/      NSH desktop shell: screen, keypad, home, app frames  (publish = false)
  study-calc-app/     binary `study-calc`                                (publish = false)
fixtures/     golden corpora (expr -> display), .tns sample documents
```

Rule: every crate below `study-calc-ui` is pure Rust with no windowing/async deps, so the
whole engine is testable from `cargo test` and a `tn` CLI reads the same goldens.

## UI: NSH (decided)

Four candidates were built and measured with the same app (`ui-spike/`). NSH wins
on the two things this app is made of — a custom-drawn screen and idle time:

| Criterion | NSH 0.8 | Numbers for the others |
| --- | --- | --- |
| Idle CPU | **0 % of a core** | egui ~97 % (reproduced with a one-label control app), Slint 0, Exact 0 |
| Working set / private | **50 / 30 MB** | Slint 81 / 97 MB, Exact 63 / 47→81 MB, egui 232 / 407 MB |
| Redraw cost | ~4.4 ms per "new wave + repaint" | Slint 4.3, egui 11–30 (noisy), Exact 7.1 at a third of the samples |
| Startup | 189 / 162 ms | Slint 187 / 224, egui 212 / 226, Exact 135 / 99 |
| Drawing API | `canvas(|…| Painter)` with `move_to`, `line_to`, `arc`, `fill_text`, `stroke_color`, `line_width` | Slint needs SVG path strings, egui has a painter, Exact uses SVG in Contract |
| Authoring | Rust only: `#[component]`, `nsh init --template rust`, no TSX/JS | Slint needs `.slint` markup, Exact needs Contract |
| Theme | `nsh_base::theme()` tokens, adaptive light/dark | per-framework equivalents |
| Binary | 42.5 MB | Slint 11.7, egui 14.7, Exact 41.4 |

Constraints this choice locks in:

- **Pin `nsh-* = "0.8"`** (crates.io, Rust 1.97+, Apache-2.0) and upgrade
  deliberately: it is pre-1.0 and its API moves. `Cargo.lock` is committed.
- `study-calc-ui` is the only crate that may import `nsh_*`; nothing below it does.
  If NSH has to be swapped, the engine and the golden corpus are untouched.
- v1 targets windows/desktops only; NSH's iOS/Android/web targets are not in scope.
- Painting is in **layout points**, so widgets take their size from `on_layout`
  rather than assuming pixels; the graph canvas and key grid need that to stay
  DPI-correct.
- The keypad is plain NSH views (`on_press`, `active`, `theme()`), never a bitmap
  skin: every key is a real element, so keyboard, mouse and tests hit one handler.

## Platforms (decided order)

`study-calc` is one workspace with four surfaces, built in this order. Each stage
must not close a door the next one needs.

| Stage | Target | What it needs | Gate before it starts |
| --- | --- | --- | --- |
| 1 | engine crates | nothing | portability rules below |
| 2 | `study-calc-app` CLI | `std` only, no UI deps | P0–P3 goldens green |
| 3 | desktop UI (NSH, Windows first, then macOS/Linux) | `nsh-platform-windows` | P5 `.tns` round-trip |
| 4 | Android | NDK + `nsh package --target android` | a CAS answer for mobile (below) |
| 5 | iOS | **a Mac with Xcode** — this machine is Windows | same as Android |

A web (WASM) build comes nearly free after stage 3 (NSH packages it, and the engine
is pure Rust), but it is not planned work.

### Portability rules for the engine (enforced from P0)

- Only `study-calc-giac` may spawn a process or read `PATH`. Nothing else in the
  engine may call `std::process`, `std::env::var` for configuration, or assume a
  filesystem layout: paths and settings come in as arguments.
- No UI, async runtime, or windowing dependency below `study-calc-ui` (already the
  rule); also no `cfg(target_os)` branches in engine crates.
- CI runs `cargo check` for `aarch64-linux-android` and `aarch64-apple-ios` on the
  engine crates from P0 onward. It costs a minute and catches desktop-isms the day
  they appear, not at stage 4.
- Goldens are plain data and run identically on every target, so a mobile build is
  checked against the same corpus as the desktop one.

### The CAS backend is the one real platform problem

`giac.exe` is a desktop subprocess. On Android/iOS there is no subprocess to spawn,
so the mobile build needs a different answer:

| Option | Mobile | Licence | Verdict |
| --- | --- | --- | --- |
| A. Numeric-only mobile build (like the non-CAS **CX II**) | easy | none | no CAS menus on phones; the trait returns `Unsupported` and the UI hides them — a real TI product configuration, not a hack |
| B. **Symbolica** in-process (Rust) | good: pure Rust, cross-compiles | free non-commercial, paid for distribution | the clean path if mobile CAS matters; one more `Cas` impl, same goldens |
| C. libgiac via FFI, cross-compiled | hard (C++17 + GMP/MPFR for two more targets) | **GPL-3+**: linking it into the app puts the whole distributed binary under GPL — awkward with App Store terms | not recommended |

Desktop stays on the subprocess: our code is not linking GPL code, it invokes a
program the user installs, which keeps the engine's `MIT OR Apache-2.0` intact.
Bundling `giac.exe` in an installer would be distributing a GPL binary, with its
source-offer obligations — a decision for packaging day, not now. (This is the
usual reading of GPL, not legal advice.)

So `study-calc-cas` is a trait with three possible implementations, and the UI asks
the trait which commands exist instead of hard-coding a menu. That decision is
worth honouring from P1, because it is the difference between an afternoon and a
rewrite at stage 4.

## Why subprocess for Giac, not FFI

`giacrs` assumes a system libgiac of the host ABI. On Windows the only practical
libgiac is the Cygwin/MinGW build shipped with Xcas while our Rust is MSVC —
linking those is a losing fight (the shipped `giac.dll` is Cygwin-linked).

Measured behaviour of `C:\xcas\giac.exe` (1.9.0-56):

| Mode | Result |
| --- | --- |
| `giac.exe "expr"` | clean answer after stripping banner/`//`/`Added` lines, ~0.25 s |
| piped multi-line stdin | **hangs after the first command** (readline, non-tty) |
| `giac.exe -io` | needs xcas's private handshake; not documented |
| `giac.exe "a;b;c"` | one comma-joined line — ambiguous split when a result contains commas |

So: **one `giac.exe` call per CAS command with a per-call mode prefix, results
cached.** 0.25 s per user-triggered CAS action is below what the device itself
takes, and graph sampling never touches Giac (our own evaluator does it).
`shortcut: one process per CAS command (~0.25 s), upgrade to a pty/-io session if
latency ever becomes visible.`

Giac's reply is text in its own `gen` dialect (`solve` returns `list[-2,2]`), so
`study-calc-giac` parses it into our AST and `study-calc-value` re-renders it — Giac strings never
reach the screen. `study-calc-cas` is a trait, so an FFI or pty backend can replace the
subprocess without touching callers.

## Engineering conventions

Chosen once so they do not get re-argued in review.

- **TDD on the engine.** A behaviour gets a fixture before it gets code. "Fixes a
  bug" means a case that failed, added to the corpus.
- **Layout.** `crates/<name>/src/lib.rs`, tests either inline (`#[cfg(test)]`) or in
  `tests/` when they need fixtures. Files stay under ~400 lines; a file past 600 is
  a design smell to split, not a longer file to keep.
- **Public API.** Engine crates are libraries: `#![deny(missing_docs)]`, no
  `pub(crate)` leakage, errors as typed enums (no `String` errors across crate
  boundaries), and `Result` in every fallible signature.
- **No panics on user input.** Parse and evaluate errors are values; `unwrap` only
  where a fixture proves it cannot fail, and `expect` carries a sentence.
- **Lints.** Workspace `[workspace.lints.rust] unsafe_code = "forbid"` in the
  engine (the NSH UI is excluded: its platform code needs its own policy),
  `clippy::all` warnings and `cargo fmt --check` in CI. `clippy::pedantic` stays
  off for now: it reports ~40 findings that are mostly casts and `# Errors` docs,
  to be taken in one pass with the P1 API change rather than as noise per PR.
- **Determinism.** No wall-clock, randomness or hash-iteration order in the engine:
  the same input and settings give the same display, forever. Where the device is
  random, the seed is an argument.
- **Commits.** Conventional commits, one phase per PR, the fixture diff in the PR
  description — a numbers change is the reviewable part.

## Phase plan

Acceptance criteria are the test suites, not vibes.

### P0 — Foundations (value + parse + CLI + golden harness)

- `study-calc-value`: `Number` = exact rational / decimal float (14 significant digits) /
  complex / integer + unit; display formatting per `Float`, `Fix n`, `Sci n`,
  `Auto`/`Approx` modes.
- `study-calc-parse`: TI grammar — `^` right-assoc and binding tighter than unary minus,
  implicit multiplication, `→` store, `with`/`|`, `=` vs `==`, lists/matrices,
  string literals for units.
- `study-calc-cli`: read an expression, print the result exactly as the device screen
  would (one scalar per line, `...` for lists).
- Golden harness: `fixtures/*.toml` → `(settings, input, expected_display)`.

Accept: ≥300 golden cases green; `sin(30)` in degrees → `1/2`; `2(3+4)` → `14`;
`1/3+1/6` → `1/2`; `1.5` differs correctly between exact and approx modes.

### P1 — CAS surface on Giac

- `study-calc-cas` covers what the device's `Algebra`, `Calculus`, `Matrix` menus expose;
  `study-calc-giac` maps TI command names (`comDenom`, `rref`, `Σ`, `lim`) to Giac, plus a
  display normaliser so Giac's output form is re-rendered by `study-calc-value`.
- Tests compare *equivalence classes*, not strings (`is_equal(a,b)` via Giac
  `simplify(a-b)==0`).

Accept: every CAS menu item has ≥1 golden; `solve`, `factor`, `diff`, `∫`, `Σ`,
`lim`, `det`, `rref`, `eigenvals` covered; no Giac text leaks to the screen.

### P2 — Evaluation semantics & full function library

- Modes: Angle (deg/rad/grad), Real/Complex, Exact/Approx, Base (bin/oct/dec/hex),
  `i` handling, `EE` exponent entry.
- Library parity: trig + inverse + hyperbolic, logs, roots, factorial/gamma,
  combinatorics, complex, lists, matrices, statistics, distributions, number
  theory (gcd, lcm, primes, mod), unit conversion, financial (npv, tvm).
- Undefined/domain errors match device wording (`domain error`, `Error: …`).

Accept: a coverage matrix listing every documented device function → status
(implemented / golden / out of scope); nothing silently missing.

### P3 — Graph mathematics

- Function/parametric/polar/sequence/scatter sampling, window (`ZoomFit`,
  `Box Zoom`, `ZoomData`), trace, analysis (zero, minimum, maximum, intersect,
  dy/dx, integral, inflection), tables, inequality shading, statistics plots,
  regression fits.
- Purely numeric module; no drawing. Output = polylines + analysis results.

Accept: window/sampling goldens; analysis results inside device tolerance;
`ZoomFit` rounds to the device's documented window rules.

### P4 — deferred past v1: Spreadsheet + Data & Statistics

Cell model, formulas, ranges, sort/fill, column formulas, distributions,
regression tables. Kept in the trait/graph-maths design only where Graphs needs
it (stat plots, regression curves).

### P5 — `.tns` documents

- Reader: zip inflate + DES decrypt → `Document.xml` / `ProblemN.xml`.
- Writer: reuse `luna-nspire` (MPL-1.1) for byte-identical output; own XML
  serialiser for the Calculator and Graphs page payloads.
- Round-trip tests against files saved by the real software.

Accept: open/save round-trip loses nothing; a file saved by us opens in the real
CX II software; a file saved by the real software opens in ours.

### P6 — NSH desktop shell

- Keypad views bound to `study-calc-keypad` actions (every key present, 2nd/ctrl layers),
  screen pane, history/scrolling, Home/Scratchpad, app switcher, page layouts
  (1–4 panes), catalog/vars/templates, Settings dialog.
- Screen text and maths drawn with NSH's canvas + text so the entry line can carry
  fractions, radicals and superscripts (our own layout, driven by the AST).

Accept: keyboard + click parity with P0/P1 goldens; no behaviour that exists only
in the UI; the window scales to a phone-sized viewport with the same keypad.

### P7 — deferred past v1: remaining apps

Geometry, Notes, Program Editor with the Nspire Lua API (`mlua`), Python
(restricted subset), DataQuest, exam mode, localisation. `study-calc-parse`/`study-calc-value`
keep the holes they need (strings, lists) but nothing is built for them now.

## Fidelity strategy

1. **Spec first, code second**: one doc per subsystem (`docs/spec/*.md`) stating
   device behaviour in testable sentences; each sentence becomes a golden.
2. **Oracle**: the installed 5.4 trial drives expected values/screens (dev-time
   only, never shipped). Goldens are compared as *equivalence* for CAS results and
   byte-exact for display after the normaliser.
3. **Differential runs**: random expressions through both `giac.exe` and the real
   software, ranked by divergence.

### Oracle: what is obtainable without hardware

| Source | Version | Notes |
| --- | --- | --- |
| CX CAS Student Software *trial* (direct MSI, no licence key) | 5.4.0.259 | 355 MB, per-machine install (admin/UAC). CX-II-era engine. |
| "Teacher Software 90-day trial" page | 4.5.0.1180 | older CX-era build; only useful for legacy docs |
| winget `TexasInstruments.TI-Nspire.CXCASStudent` | 6.3.0.119 | current release, needs a licence number that ships with hardware |
| TI-Nspire CX II CAS *online* calculator | current | browser, subscription-gated |

Installed at `C:\Program Files\TI Education\TI-Nspire CX CAS Student
Software\` (5.4.0.259). It is a Java/AWT app; the first run asks for a handheld
type and offers the **TI-Nspire CX CAS / CX II CAS** pair, so the CX II CAS engine
is available even though the product name says "CX CAS". A 30-day trial, no
licence number needed; the EULA is the user's to accept.

Record the version string inside every golden file so a future 6.3 capture can
re-baseline one flag at a time.

### Capture-once rule

The trial expires, so everything needed is captured as data during the window and
committed under `fixtures/oracle/`:

1. **Math outputs** — batches of expressions through the software's Home screen,
   stored as `input → exact display text` per settings profile.
2. **`.tns` samples** — Calculator and Graphs documents saved by the software.
3. **Screenshots** — number formats, error dialogs, menu trees (text extracted to
   `fixtures/oracle/menus/*.txt`).

After capture, no test depends on the software being installed; CI runs on
fixtures alone. `.tns` samples are also the fastest way to document the format:
unzip, list entries, DES-decrypt with the published keys, diff the XML.

## Open questions (not blocking P0)

| Question | Needed by | Why it matters |
| --- | --- | --- |
| Mobile CAS: numeric-only build, or Symbolica licence? | stage 4 | decides whether phones get `solve`/`factor`; see `Platforms` |
| The domain for the NSH app id (`com.<domain>.studycalc`) | first UI build | changing it later forces a cold rebuild and leaves the old app installed |
| Distribution: free download, paid, open source? | packaging | decides GPL exposure if `giac.exe` is ever bundled, and store terms |
| Do we ship the exam-mode restriction (like the device)? | P7 | schools care; it is a product decision, not a technical one |
| Test oracle after the trial ends | after 30 days | captured fixtures keep CI honest; a second oracle session needs a licence |

## Known risks

| Risk | Impact | Mitigation |
| --- | --- | --- |
| Giac ≠ Nspire CAS output forms | fidelity gap in simplify/factor ordering | normaliser + equivalence tests, curated golden set |
| libgiac on Windows | build/ABI pain | subprocess backend; FFI later if needed |
| `.tns` per-app XML undocumented (Luna covers only Notes/Lua/Python) | save/load of Calculator and Graphs pages | reverse-engineer by diffing software-saved files |
| no framework does 2D-math typesetting (fractions, radicals, superscripts) | entry line and history are on us | own math layout in `study-calc-ui`, driven by the parsed AST |
| NSH 0.8 is young (599 crates, thin docs, pre-1.0) | API churn breaks `study-calc-ui` | pinned `0.8`, `study-calc-ui` is the only crate importing it, `Cargo.lock` committed, goldens live below the UI |
| NSH's Rust-only app path is less travelled than its TSX path | a missing widget forces hand-rolled views | spike proved canvas, text, buttons, theme, layout and press all work from Rust; the widgets we need are views we own anyway |
| egui would have been the faster iteration loop | slower UI phase | rejected on runtime behaviour (a core while idle, 8× the private memory), not taste |
| Scope: Geometry, 3D, Lua, Python | months | explicit P4/P7, gated behind P0–P6 acceptance |
| mobile has no `giac.exe` | the CAS menus on phones | `Cas` trait + "which commands exist?" query; numeric-only build or Symbolica for mobile (see Platforms) |
| iOS needs a Mac; this machine is Windows | stage 5 cannot start here | Android and desktop first; a Mac (or a cloud macOS runner) is a prerequisite, not a surprise |

## P0 follow-ups (known, deferred on purpose)

Found by the first review pass, not yet fixed. Each is small; none blocks P1.

| Item | Why it waits |
| --- | --- |
| `(-8)^(1/3)` returns a domain error; the device answers `-2` (odd rational roots) | belongs with radicals in P1's symbolic work |
| `Fix`/`Sci` are ignored for exact values (`--fix 2 "1/3"` shows `1/3`, the device shows `0.33`) | needs the device's rounding rule confirmed, then the rational is rounded half away from zero |
| `Number::exact(n, 0)` panics | changes with the P1 value type (`Number` must also hold `√2`, `π/3`, `x^2+1`) |
| `evaluate` returns `Number`, so a CAS answer has nowhere to go | P1 decision: `evaluate -> Expr` with `Number` as the leaf, or a `Symbolic` variant |
| a closed `match` for functions and `expected: usize` arity | P2's real library needs a scope/context and `Fixed/AtLeast/Range` arity |
| errors carry `String`, no source span | the P6 entry line needs a caret position: typed tokens + `Span` |
| `SIGNIFICANT_DIGITS` is a constant; the device's is a 1–14 setting | one `Settings` field now, every formatting signature later |
| 103 fixtures, not the 300 the gate wants | grows with the oracle batches; the harness now also round-trips every case |
| `√2`, `√2/2` and `π` are printed by the device in Auto and Exact; we can only print decimals | **measured**, not assumed; the fixtures mark the numeric fallback and P1's symbolic value replaces them |
| `1/0` and `0^-1` say "division by zero" | the device's wording (`undef`?) needs the oracle |

## Progress log

- **2026-12-02 — P0 skeleton running.** Workspace `study-calc` with
  `-value`, `-parse`, `-eval`, `-app`. 83 fixtures (70 cases + 13 error cases),
  25 unit tests, plus two property guards: 20 000 random inputs must never panic,
  and 5 000 parsed expressions must print back to the same value. `cargo fmt`
  clean, `clippy` clean, CLI works (`study-calc --deg "sin(30)"` → `1/2`).
  Two defects the property tests caught and fixed: a rational literal printing as
  `1/5` inside a power (re-read as a division, so it needed parentheses), and
  typed input like `1e999999999` / `9^9^9` hanging on big-int powers (now capped,
  with an `overflow` error). Display assumptions are still unverified against a
  device — an oracle pass is pending.
- **2026-12-03 — the value can hold symbols.** `Number` gained `Symbolic(Box<Expr>)`
  and the AST moved down into `study-calc-value` so the leaf crate owns it.
  Auto and Exact now print `π` and `√2` (measured), `2^0.5` in Exact is `√2`,
  `sqrt(16)` stays `4`, while Approximate still prints `3.14159265359` and
  `1.41421356237`. The printer emits `π` and `√2` and the lexer reads both back, so
  the round-trip guard still holds. Not yet: simplifying (`√8` → `2√2`,
  `π+π` → `2π`) and the radical trig values (`sin(45°)` → `√2/2`, still a decimal).
- **2026-12-03 — oracle run against the real CX II CAS (first session).** Drove
  the installed 5.4.0.259 trial by real keystrokes and read its screen; findings
  are in `docs/spec/display.md`, screenshots in `fixtures/oracle/screens/`. Four
  assumptions were wrong and the engine now follows the device:
  `Float` shows **12** significant digits (not 14, and the trial's own document
  ships `Float6`); the exponent form starts at `< 1e-3` and `>= 1e12` (not
  `1e-5`/`1e14`), with a trailing dot in a whole mantissa (`1.E-4`);
  a decimal literal is **exact only in Exact mode** (`1.5` → `1.5` in Auto,
  `3/2` in Exact, and `1.5-3/2` → `0.` vs `0`); and undefined results are values,
  not dialogs — `1/0` → `undef`, `sqrt(-1)` → `"Error: Non-real result"`. Also
  confirmed: `6/2(1+2)` → `9.`, so implied multiplication has the same precedence
  as `/`, left to right. Still unrepresentable, and now visibly so: Auto and Exact
  print `π` and `√2`, which our `Number` cannot hold — that is the P1 value-type
  decision, measured rather than guessed.
- **2026-12-02 — first review pass triaged.** Fixed from it: `tan(90°)` returned
  `1.6e16` instead of `undef` (the tangent poles are now in the degree table);
  gradians normalised onto the same table (`sin(100 grad)` → `1`); an approximate
  zero now keeps its dot (`sin(pi-pi)` → `0.`, while `sin(0)` stays exact);
  `1e9999999999` parsed silently as `1` and `1E-2147483648` overflowed `i32` —
  exponents are now `i64` with a hard bound; nesting is capped at 200 levels
  (deep parens overflowed the stack, which no handler can catch); juxtaposed
  literals are refused (`2 3`, `(1+2)3`) while `2x`, `2(3+4)` still work; the
  two domain errors collapsed into one; `--2` is an expression, not an option.
  The corpus is 103 cases and the harness now round-trips every one through its
  printed form.

## Next actions

1. `cargo init` the workspace as `study-calc` + `study-calc-value` (number model,
   modes, TI display formatting) with its tests.
2. `study-calc-parse` + the `study-calc` CLI REPL, then the golden harness and the
   first 100 cases.
3. Install/verify Giac: `C:\xcas\giac.exe` is there; write the `study-calc-giac` smoke test
   (`factor(x^2-1)`) and the reply parser.
4. `study-calc-graph` window/sampling/trace maths.
5. `study-calc-ui` skeleton in NSH: window, screen pane, key grid from
   `study-calc-keypad`.
6. Capture oracle goldens and `.tns` samples while the trial is live.
7. Stage 4 gate: decide mobile CAS (numeric-only vs Symbolica) before any Android
   work starts.
