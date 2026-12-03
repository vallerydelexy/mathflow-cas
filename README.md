# study-calc

> **Rename planned.** The repository is `mathflow-cas`; the crates here still say
> `study-calc`. Decided: crates become `mathflow-cas-*`, the binary `mathflow-cas`.
> Steps and risks: `docs/rename-plan.md`.

A calculator that behaves like a **TI-Nspire CX II CAS**: same number model, same
entry grammar, same menus, same graph analysis — and it opens and saves real
`.tns` documents. Desktop first, phones later, one Rust core underneath.

> **Not affiliated with Texas Instruments.** TI-Nspire is a trademark of Texas
> Instruments. This is an independent work-alike; it ships none of TI's software,
> firmware, fonts or artwork, and the UI is our own, not a device skin.
>
> The device's screen, key matrix and command set are matched for behavioural
> compatibility, which is the interoperability goal of this project.

**Status: P0 core running.** `study-calc-value`, `-parse`, `-eval` and the
`study-calc` CLI build and pass 103 fixtures plus 37 tests, including two property
guards (20 000 random inputs must not panic; every fixture must re-read from its
printed form). No UI yet — the shell arrives at P6, and the four UI demos in
`ui-spike/` are what chose NSH.

## What it will do (v1)

- **Calculator app** — exact and approximate arithmetic, 12 significant digits
  (measured on the device's `Float` setting),
  rationals, complex numbers, units, degrees/radians/gradians, and the full
  function library, with the device's own display formatting (`Float`, `Fix 3`,
  `Sci 2`, `Auto`, `Approx`).
- **CAS** — `simplify`, `expand`, `factor`, `solve`, `diff`, `∫`, `lim`, `Σ`,
  matrices, on top of Giac.
- **Graphs app** — function/parametric/polar/sequence plots, window and `ZoomFit`,
  trace, zero / minimum / maximum / intersect / dy/dx / integral.
- **`.tns` documents** — read and write the real format (TI zip container with
  DES-encrypted entries), so documents round-trip with the real software.

Not in v1: Geometry, Lists & Spreadsheet, Data & Statistics, Notes, DataQuest,
Lua programming, Python. Those are planned after the calculator is right.

## Layout (planned)

```
crates/
  study-calc-value/   number model + display formatting        (pure, no deps)
  study-calc-parse/   TI grammar: precedence, implicit ×, 2D templates
  study-calc-cas/     `Cas` trait: what symbolic work the app can ask for
  study-calc-giac/    `Cas` built on giac.exe (desktop)
  study-calc-eval/    function library, modes, settings, variables
  study-calc-graph/   window math, sampling, trace, analysis   (no drawing)
  study-calc-stats/   distributions, regressions
  study-calc-keypad/  key matrix → actions state machine       (headless)
  study-calc-tns/     .tns read (zip + DES) and write
  study-calc-ui/      NSH desktop shell                       (not published)
  study-calc-app/     the `study-calc` binary                 (not published)
fixtures/             golden corpora: settings + input + expected display
ui-spike/             the four-way framework comparison and its benchmark
PLAN.md               the plan: phases, acceptance criteria, risks, decisions
```

Rule: everything below `study-calc-ui` is pure Rust with no windowing, async or
process-spawning dependency, so the whole engine is testable from `cargo test` and
the same corpus runs on every target — including phones.

## Decisions already made

| | |
| --- | --- |
| Name | product `study-calc`, crates `study-calc-*` (all free on crates.io) |
| UI | **NSH 0.8** — 0 % idle CPU, ~50 MB, a real canvas-2D painter in Rust, no TSX |
| CAS | **Giac** behind a `Cas` trait, one `giac.exe` call per command (~0.25 s), replies parsed into our AST |
| Number rendering | always ours (`study-calc-value`); Giac text never reaches the screen |
| Scope | Calculator + Graphs, `.tns` compatible |
| Order | engine → CLI → desktop UI → Android → iOS |
| Licence | engine crates `MIT OR Apache-2.0`; the app TBD |

Why NSH and not egui/Slint/Exact: `ui-spike/README.md`. The numbers are in
`ui-spike/BENCH.md` — the short version is that egui held a full core while idle
(97 % of one core, reproduced with a one-label control app) and the other three
sat at 0 %.

## Two rules the device proved

Both were settled by typing into the real CX II CAS with `Display Digits = Fix 2`,
not by reading a manual.

**1. Display is presentation only; it never changes the value.** The digits setting
reaches approximate results and stops there: `1/3`, `1/8`, `22/7` and `π` keep
their exact form, while `2^0.5` → `1.41`, `1.0/3` → `0.33` and `0.1+0.2` → `0.30`
obey it — and `1/3*3` → `1` proves nothing was rounded on the way out. `Fix` pads to
the digit count rather than trimming. So the kind of a value decides its rendering,
and a formatting setting can never silently decimalise an exact answer. Our
`format(value, settings)` is a pure function for exactly this reason.

**2. Graph evaluation is numeric, and it compiles.** Axis labels are decimals even
with Calculation Mode = Exact, so the Graphs app never evaluates through the CAS.
The expression is compiled to a linear form with a slot per variable, which is why
binding `x` costs a store rather than a rebuild. We have the parse and the
interpretation; the compiled form and a variable `Scope` are on the list, and
`Curve` currently substitutes by rebuilding the tree per sample (a `shortcut:`
comment marks it).

## Definition of done

Not "looks right". Each behaviour is a fixture:

```
settings: angle=deg, mode=exact, float=auto
input:    sin(30)
expected: 1/2
```

A phase is finished when its corpus passes. CAS results are compared by algebraic
equivalence (never by string equality), display output byte-exactly after our
renderer, and the corpus is plain data so it outlives any framework or CAS swap.

## Roadmap

| Stage | What | Gate |
| --- | --- | --- |
| P0 | `value` + `parse` + CLI + golden harness | 300+ fixtures green |
| P1 | `cas` trait + Giac backend | every CAS menu item has a fixture |
| P2 | evaluation semantics + full function library | coverage matrix, nothing missing silently |
| P3 | graph mathematics (as text: windows, trace, analysis) | numeric fixtures |
| P5 | `.tns` read/write (P4, spreadsheet, is deferred) | round-trip with files the real software saved |
| P6 | NSH desktop shell + keypad | UI passes the same fixtures |
| stage 4+ | Android, then iOS (needs a Mac) | a mobile CAS answer; see `PLAN.md` |

## Try the UI spike

```sh
cd ui-spike
cargo run -p egui-demo
cargo run -p slint-demo
cargo run -p nsh-demo      # the chosen one
```

Each opens a window with a grid, a plotted curve and a **Randomize** button.
`ui-spike/BENCH.md` explains how the numbers were taken.

## Licence

Engine crates: `MIT OR Apache-2.0`. The application's licence is not decided yet
(see the open questions in `PLAN.md`).

## Contributing

Conventional commits, one phase per change, a fixture diff in the description.
`cargo fmt --check`, `clippy` clean, `#![deny(missing_docs)]` on published crates,
and no `unsafe` in the engine.
