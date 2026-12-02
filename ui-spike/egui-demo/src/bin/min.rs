// A bare egui app (no canvas, no graph) to tell eframe's own loop cost apart
// from our drawing cost.
use eframe::egui;

struct Bare;

impl eframe::App for Bare {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        ui.label("bare");
    }
}

fn main() -> eframe::Result<()> {
    eframe::run_native(
        "egui bare",
        eframe::NativeOptions {
            vsync: false,
            ..Default::default()
        },
        Box::new(|_cc| Ok(Box::new(Bare))),
    )
}
