use graph_core::{curve_path, grid_path, Wave};
use slint::SharedString;

slint::include_modules!();

const W: f32 = 800.0;
const H: f32 = 500.0;

fn apply(ui: &AppWindow, wave: &Wave) {
    ui.set_grid(SharedString::from(grid_path(W, H)));
    ui.set_curve(SharedString::from(curve_path(wave, W, H, 600)));
    ui.set_label(SharedString::from(wave.label()));
}

fn main() -> Result<(), slint::PlatformError> {
    let ui = AppWindow::new()?;
    apply(&ui, &Wave::random());

    let weak = ui.as_weak();
    ui.on_randomize(move || {
        if let Some(ui) = weak.upgrade() {
            apply(&ui, &Wave::random());
        }
    });

    ui.run()
}
