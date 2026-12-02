//! The app's UI in plain Rust: a canvas drawing a random curve, and a button.

use graph_core::{map_to_box, Wave, X_MAX, X_MIN};
use nsh_base::theme;
use nsh_core::color::rgb;
use nsh_core::element::desktop::window as app_window;
use nsh_core::prelude::*;

const W: f32 = 800.0;
const H: f32 = 500.0;

fn draw(wave: Wave) -> Painter {
    let mut p = Painter::new()
        .stroke_color(rgb(0x2a2f3a))
        .line_width(1.0)
        .begin_path();
    for i in 0..=10 {
        let x = W * i as f32 / 10.0;
        p = p.move_to(x, 0.0).line_to(x, H);
    }
    for i in 0..=6 {
        let y = H * i as f32 / 6.0;
        p = p.move_to(0.0, y).line_to(W, y);
    }
    p = p.stroke();

    let zero_x = (0.0 - X_MIN) / (X_MAX - X_MIN) * W;
    p = p
        .stroke_color(rgb(0x4a5260))
        .line_width(1.5)
        .begin_path()
        .move_to(zero_x, 0.0)
        .line_to(zero_x, H)
        .move_to(0.0, H / 2.0)
        .line_to(W, H / 2.0)
        .stroke();

    p = p.stroke_color(rgb(0x4da3ff)).line_width(2.0).begin_path();
    for (i, point) in wave.sample(600).into_iter().enumerate() {
        let (x, y) = map_to_box(point, W, H);
        p = if i == 0 { p.move_to(x, y) } else { p.line_to(x, y) };
    }
    p.stroke()
}

#[component]
pub fn App() -> impl IntoElement {
    let wave = signal(Wave::random());
    let content = move || {
        view()
            .flex_1()
            .bg(move || theme().background)
            .text_color(move || theme().foreground)
            .child(
                view()
                    .flex_1()
                    .p(px(12.0))
                    .gap(px(10.0))
                    .flex_col()
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap(px(10.0))
                            .child(
                                view()
                                    .px(px(16.0))
                                    .py(px(8.0))
                                    .rounded(px(8.0))
                                    .bg(move || theme().primary)
                                    .active(|s| s.opacity(0.6))
                                    .on_press(move || wave.set(Wave::random()))
                                    .child(
                                        text("Randomize")
                                            .text_size(px(16.0))
                                            .text_color(move || theme().primary_foreground),
                                    ),
                            )
                            .child(text(move || wave.get().label()).text_size(px(14.0))),
                    )
                    .child(canvas(move || draw(wave.get())).w(px(W)).h(px(H))),
            )
    };
    app_window().id("main").content(content)
}
