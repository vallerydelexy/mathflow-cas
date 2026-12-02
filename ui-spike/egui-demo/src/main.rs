use eframe::egui;
use graph_core::{map_to_box, Wave, X_MAX, X_MIN};

const PLOT: egui::Vec2 = egui::vec2(800.0, 500.0);
const GRID: egui::Color32 = egui::Color32::from_rgb(42, 47, 58);
const AXIS: egui::Color32 = egui::Color32::from_rgb(74, 82, 96);
const CURVE: egui::Color32 = egui::Color32::from_rgb(77, 163, 255);

struct Demo {
    wave: Wave,
}

impl eframe::App for Demo {
    // egui 0.38 hands the app a `Ui`, not the `Context`.
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // Ask for one repaint an hour from now instead of eframe's default spin.
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_secs(3600));
        {
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if ui.button("Randomize").clicked() {
                    self.wave = Wave::random();
                }
                ui.monospace(self.wave.label());
            });
            ui.add_space(8.0);

            let (response, painter) = ui.allocate_painter(PLOT, egui::Sense::hover());
            let rect = response.rect;
            painter.rect_filled(rect, 0.0, egui::Color32::from_rgb(15, 17, 21));

            let at = |x: f32, y: f32| rect.min + egui::vec2(x, y);
            for i in 0..=10 {
                let x = PLOT.x * i as f32 / 10.0;
                painter.line_segment([at(x, 0.0), at(x, PLOT.y)], egui::Stroke::new(1.0, GRID));
            }
            for i in 0..=6 {
                let y = PLOT.y * i as f32 / 6.0;
                painter.line_segment([at(0.0, y), at(PLOT.x, y)], egui::Stroke::new(1.0, GRID));
            }
            let zero_x = (0.0 - X_MIN) / (X_MAX - X_MIN) * PLOT.x;
            painter.line_segment(
                [at(zero_x, 0.0), at(zero_x, PLOT.y)],
                egui::Stroke::new(1.5, AXIS),
            );
            painter.line_segment(
                [at(0.0, PLOT.y / 2.0), at(PLOT.x, PLOT.y / 2.0)],
                egui::Stroke::new(1.5, AXIS),
            );

            let points: Vec<egui::Pos2> = self
                .wave
                .sample(600)
                .into_iter()
                .map(|p| {
                    let (x, y) = map_to_box(p, PLOT.x, PLOT.y);
                    at(x, y)
                })
                .collect();
            painter.add(egui::Shape::line(points, egui::Stroke::new(2.0, CURVE)));
        }
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([860.0, 640.0])
            .with_title("egui - random graph"),
        ..Default::default()
    };
    eframe::run_native(
        "egui demo",
        options,
        Box::new(|_cc| Ok(Box::new(Demo { wave: Wave::random() }))),
    )
}
