# UI spike: Slint vs egui vs NSH vs Exact

**Decision: NSH** — see `../PLAN.md`, section "UI: NSH (decided)". The other three are kept for the record.

The same tiny app in each: a grid, one plotted curve, one **Randomize** button.
Shared math lives in `graph-core` (130 lines, 40 of them tests).

```
ui-spike/
  graph-core/    the random wave, sampling, world->box mapping, SVG path strings
  egui-demo/     immediate mode, paints shapes on a painter
  slint-demo/    declarative .slint + Rust, curve is SVG path data in a Path
  nsh-demo/      Rust-only NSH component, curve painted with a canvas-2D API
  exact-demo/    Exact (expo/exact) app: Contract view + a Rust data crate
  shots/         what each one actually rendered (verified by clicking Randomize)
```

Run any of them:

```sh
cargo run -p egui-demo
cargo run -p slint-demo
cargo run -p nsh-demo
```

Exact is not a crate: it is a checkout plus a generated workspace
(`D:\Documents\Projects\intanm\exact`, Bun 1.4.5, Rust 1.99.1).

```sh
cd exact-demo
bun exact.mjs contract build app.contract --json --errors-only   # compile the view
bun exact.mjs windows                                            # dist-windows/GraphSpike.exe
```

Runtime numbers (CPU, memory, startup, redraw cost) are in **[BENCH.md](BENCH.md)**.

## Build-time figures (Windows, MSVC, debug build)

| | egui 0.38 | Slint 1.19 | NSH 0.8 |
| --- | --- | --- | --- |
| Transitive crates | 225 | 327 | 599 |
| Binary (debug) | 47.0 MB | 24.4 MB | 85.6 MB |
| Own code (lines) | 75 | 27 Rust + 54 `.slint` | 113 |
| First build | fastest of the three | ~1m30s of its own crates | slowest (GPU/engine stack) |
| Rust-only UI | yes | no (`.slint` markup + Rust) | yes (`#[component]`, TSX optional) |
| Widgets | built in, plain | `std-widgets`, skinnable | themed, adaptive light/dark |
| Custom drawing | `Painter` + `Shape` on a `Ui` | `Path { commands: "<svg path>" }` | `canvas(|â€¦| Painter)` â€” move_to/line_to/arc/fill_text |
| Theme tokens | `Visuals` struct | colours written in `.slint` | `nsh_base::theme()`, adaptive |
| Dev loop | rebuild + run | rebuild + run (+ `slint-viewer` for the markup) | rebuild + run (`nsh run` not needed) |

## What the spike actually taught us

**egui** â€” least ceremony for a custom-drawn surface: one `impl eframe::App::ui`,
allocate a painter, push a polyline. Every pixel is our job, which is what a
calculator screen is. Note: 0.38 replaced `update(&Context)` with `ui(&mut Ui)`,
so most examples online are out of date. Text input/IME and accessibility are
functional but the least polished of the three.

**Slint** â€” the smallest binary and the nicest separation (markup for the shell,
Rust for the model). Drawing past primitives means handing SVG path **strings** to
`Path`; that means building a string per redraw â€” fine for "recompute when the
function changes", wasteful for a live trace cursor or animation. Widgets
(buttons, text fields) are ready-made and skinnable, so a non-device-faithful
keypad/screen shell is quick. Two syntax traps hit here: layouts want
`alignment:`, text wants `vertical-alignment:`.

**NSH** â€” the best drawing API for our use case: a real canvas-2D surface
(`begin_path`, `move_to`, `line_to`, `arc`, `fill_text`, `stroke_color`,
`line_width`) that replays natively, plus theme tokens that adapt to light/dark,
and a Rust-only app template (`nsh init --template rust`) so no TSX is needed.
Cost: 599 crates, an 85 MB debug binary, a young 0.8 API (docs are thin compared
to egui/Slint), and the framework's centre of gravity is mobile/web parity we
don't need yet. Its window title didn't render in our capture either.

**Exact** — the newest and most opinionated: the view is **Contract**, a small
strictly typed UI language, and app logic is TypeScript or Rust (this demo has no
JavaScript at all; its Rust crate answers no sources, and the whole wave —
sampling, `sin`, string building — is Contract). Drawing is SVG in Contract, so
the curve is the same "polyline of points" trick as Slint, but with `range`/`map`
and `sin` available in the language itself. It starts fastest (~100 ms) and idles
free, and the native Windows button looks like Windows because it is. Costs:
pre-1.0, no releases (you build from a checkout), a 594 MB checkout generating a
5.6 GB `target/`, a pinned Bun version, one transient `cl.exe` failure on the
first build, and no `random()` in Contract — the demo drives a Lehmer generator
from `state` instead, so each press differs but the sequence is deterministic.

## Which fits the calculator

The app is a dense, custom-drawn screen (entry line with 2D math, history, graph
canvas, menus) plus a keypad of buttons, and the user does not want a
device-faithful skin. That argues:

- **egui** if the priority is "paint everything ourselves, iterate fast, fewest
  moving parts". Strongest for the graph canvas and the 2D math layout.
- **Slint** if the priority is native widgets, small binaries and a declarative
  shell, accepting string-path drawing for the canvas.
- **NSH** if the priority is the best 2D drawing API plus later iOS/Android, and
  we accept a bigger, younger dependency tree.
- **Exact** if we want the fastest startup, a tiny declarative view language and
  mobile/desktop from one source, and we accept a pre-1.0 framework that can only
  be built from a checkout — plus the fact that its UI language is Contract, not
  Rust, which is a real commitment for a team that wants one language.

Nothing here is binding: the engine crates (`tn-value`, `tn-parse`, `tn-cas`, â€¦)
do not depend on the UI choice, which is why the plan puts them first.

## Screenshots

`shots/egui.png`, `shots/slint-fixed.png`, `shots/nsh.png`, and the `*-after.png`
pairs taken after clicking Randomize in each.
