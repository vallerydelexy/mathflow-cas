# CPU and memory: Slint vs egui vs NSH vs Exact

Release builds, same app in all four (grid + curve + Randomize), measured on one
machine with `bench.ps1`. Raw runs are in `bench-results/*.json`.

## Machine and method

- Windows 11 (10.0.26120), Intel i3-12100F (4C/8T), 32 GB RAM, Radeon RX 6400.
- `cargo build --release` for the three Rust frameworks (**10m48s cold**, one
  workspace, one target dir). Exact's run comes out of its own generated
  workspace: first Windows build **~13 min** (one transient `cl.exe` C1056
  failure compiling `ring`, fixed by retrying), 5.6 GB of `target/`.
- Startup: spawn → `MainWindowHandle != 0`, polled every 20 ms.
- Idle: after 1.5 s settle, CPU time over 5 s with the window up and untouched.
- One **click** = one press of Randomize = a new wave + full redraw. 300 presses,
  15 ms apart, real `mouse_event` on the actual button.
- CPU from `Process.TotalProcessorTime` (15.6 ms tick), memory from
  `WorkingSet64`, `PrivateMemorySize64`, `PeakWorkingSet64`.
- Two runs per app; the table shows both.

## Results

| | egui 0.38 | Slint 1.19 | NSH 0.8 | Exact (pre-1.0) |
| --- | --- | --- | --- | --- |
| Binary | 14.7 MB | 11.7 MB | 42.5 MB | 41.4 MB |
| Startup to window | 212 / 226 ms | 187 / 224 ms | 189 / 162 ms | **135 / 99 ms** |
| **Idle CPU** | **97.8 % / 97.5 %** | **0 % / 0 %** | **0 % / 0 %** | **0 % / 0 %** |
| Working set after start | 231 / 234 MB | 81 / 81 MB | **50 / 50 MB** | 63 / 63 MB |
| Peak working set | 233 / 235 MB | 104 / 104 MB | **52 / 52 MB** | 74 / 74 MB |
| Private bytes | 406 / 408 MB | 97 / 97 MB | **30 / 33 MB** | 47 / 81 MB |
| CPU per click | 10.9 / 29.6 ms | 4.5 / 4.3 ms | 4.6 / 4.2 ms | 7.1 / 7.6 ms |
| CPU during storm (of one core) | 34.5 % | 14.3 % | 14.4 % | 22.1 / 23.3 % |
| Idle memory drift (5 s) | 0.15 MB | 0.02 MB | 0.02 MB | 0.02 MB |

**Not apples to apples:** the three Rust demos sample the curve 600 times per
press; the Contract app samples 201 (Contract builds the polyline from
`range(201)`). Divide Exact's 7.1–7.6 ms by three and it lands beside Slint and
NSH.

## The egui idle CPU is the headline, and it is not our drawing

A control app — eframe 0.38, one `ui.label("bare")`, no canvas, no graph — was
built and measured the same way: **96.2 % of a core while idle, 265 MB working
set**. So the burn comes with the framework's default event loop on this machine,
not with our painter: asking for one repaint per hour
(`ctx.request_repaint_after(3600s)`) changed nothing, and minimising the window
changed nothing (96.9 %).

That means on this setup an eframe 0.38 app holds a core busy for its whole life.
For a calculator — an app that is open while the user thinks — that is heat and
fan noise for no frames. It may well be driver- or version-specific (glow on the
Radeon driver is the prime suspect, and eframe 0.38 is recent), but it is what
you get today; settling it needs the `wgpu` renderer, an older eframe, or a
second machine.

egui's per-click CPU (11–30 ms, noisy) is inflated by that same spin competing
with itself; its incremental cost of one redraw is probably in the same few-ms
class as the rest.

## What the numbers say for the calculator

- **Idle behaviour**: Slint, NSH and Exact are event-driven and cost nothing when
  nothing happens. That is the right shape for this app, and it is not a
  micro-optimisation: it decides whether the clone is usable on a laptop.
- **Memory**: NSH is leanest (50 MB working set / 30 MB private), Exact and Slint
  are mid-field (63 / 81 MB working set), egui is 8× NSH private (406 MB).
  Exact's private bytes grow 47 → 81 MB over 300 presses and do not come back
  down; the others stay flat.
- **Redraw cost**: all four are within a few ms per "regenerate the curve and
  repaint" once you equalise the sample count. Any of them can carry an
  interactive graph, including a dragged trace cursor.
- **Startup**: Exact is fastest (~100 ms, it is built for that), the others a
  fifth of a second. Irrelevant to the decision.
- **Binary size**: Slint smallest, NSH/Exact around 41 MB.

## Caveats

- One machine, one GPU, two runs. The ranking is clear where the gap is 95 % vs
  0 %, not where it is 4.4 vs 7.5 ms.
- Debug builds were not measured; they are not representative of either.
- GPU memory and frame rate were not measured (no per-process VRAM counter wired
  up), so "GPU cheap/expensive" is unproven for all four.
- The storm measures the *whole* update+redraw path, including input dispatch; it
  is not a pure render benchmark.
- Exact's numbers are for a `gpu-dev`-profile binary the CLI produced, not a
  hand-tuned release build; its curve also had a third of the samples.
