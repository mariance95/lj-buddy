//! The splash that shows while LJ Buddy opens: the JayBuddies spotlight, the name and a bar that follows each
//! step of the start, so the console only appears once the show, the last session and the outputs are ready.

use egui::{Align2, Color32, FontId, Pos2, Rect, Stroke, StrokeKind, Ui, pos2, vec2};

use crate::ui::Console;

const AMBER: Color32 = Color32::from_rgb(255, 176, 0);
const INK: Color32 = Color32::from_rgb(10, 10, 10);
const MINIMUM: f64 = 1.6;
const SPOTLIGHT: [&str; 10] = ["...####...", "...####...", "...####...", "..######..", "..#....#..", ".#......#.", ".#......#.", "#........#", "#........#", "##########"];

pub struct Launcher {
    console: Option<Console>,
    step: usize,
    started: Option<f64>,
    step_started: f64,
    status: String,
    done_at: Option<f64>,
    warm_frames: u32,
    loading: Option<std::sync::mpsc::Receiver<crate::ui::Loaded>>,
}

impl Launcher {
    pub fn new() -> Self {
        Self { console: None, step: 0, started: None, step_started: 0.0, status: "Starting".into(), done_at: None, warm_frames: 0, loading: None }
    }

    fn total() -> usize {
        Console::BOOT_STEPS + 2
    }

    fn advance(&mut self, now: f64, storage: Option<&dyn eframe::Storage>) {
        match self.step {
            0 => {
                self.status = "Opening the show and the last session".into();
                self.next(now);
            }
            1 => {
                if self.loading.is_none() {
                    let stored = crate::ui::Stored::copy(storage);
                    let (send, receive) = std::sync::mpsc::channel();
                    std::thread::spawn(move || {
                        let _ = send.send(Console::load(Some(&stored)));
                    });
                    self.loading = Some(receive);
                }
                if let Some(loaded) = self.loading.as_ref().and_then(|r| r.try_recv().ok()) {
                    self.console = Some(Console::from_loaded(loaded));
                    self.loading = None;
                    self.status = "Show loaded".into();
                    self.next(now);
                }
            }
            step if step < Self::total() => {
                let waited = now - self.step_started;
                let Some(console) = &mut self.console else { return };
                let (status, done) = console.boot(step - 2, waited);
                self.status = status;
                if done {
                    self.next(now);
                }
            }
            _ => {
                if self.done_at.is_none() {
                    let resumed = self.console.as_ref().is_some_and(Console::resumed);
                    self.status = if resumed { "Back where the show was".into() } else { "Ready".into() };
                    self.done_at = Some(now);
                }
            }
        }
    }

    fn next(&mut self, now: f64) {
        self.step += 1;
        self.step_started = now;
    }

    fn draw(&self, painter: &egui::Painter, rect: Rect, now: f64) {
        painter.rect_filled(rect, 0.0, INK);
        let elapsed = now - self.started.unwrap_or(now);
        let creep = 0.85 * (1.0 - (-(now - self.step_started) / 1.2).exp()) as f32;
        let target = (self.step as f32 + if self.done_at.is_some() { 0.0 } else { creep }) / Self::total() as f32;
        let progress = target.min((elapsed / MINIMUM) as f32).clamp(0.0, 1.0);
        let centre = rect.center() - vec2(0.0, 60.0);

        let unit = 11.0;
        let frame = Rect::from_center_size(centre, vec2(16.0 * unit, 16.0 * unit));
        painter.rect_filled(frame, 0.0, INK);
        painter.rect_stroke(frame, 0.0, Stroke::new(unit, AMBER), StrokeKind::Inside);
        let glow = (0.55 + 0.45 * (now * 2.4).sin() as f32 * progress.max(0.2)).clamp(0.2, 1.0);
        for (y, row) in SPOTLIGHT.iter().enumerate() {
            for (x, c) in row.chars().enumerate() {
                if c == '#' {
                    let at = frame.min + vec2((x as f32 + 3.0) * unit, (y as f32 + 3.0) * unit);
                    painter.rect_filled(Rect::from_min_size(at, vec2(unit + 0.5, unit + 0.5)), 0.0, AMBER);
                }
            }
        }
        let beam = [frame.center() + vec2(-2.0 * unit, 1.0 * unit), frame.center() + vec2(2.0 * unit, 1.0 * unit), frame.center() + vec2(3.5 * unit, 4.8 * unit), frame.center() + vec2(-3.5 * unit, 4.8 * unit)];
        painter.add(egui::Shape::convex_polygon(beam.to_vec(), AMBER.gamma_multiply(0.18 * glow), Stroke::NONE));

        let title_y = frame.bottom() + 54.0;
        let lj = painter.layout_no_wrap("LJ".into(), FontId::proportional(46.0), AMBER);
        let buddy = painter.layout_no_wrap("Buddy".into(), FontId::proportional(46.0), Color32::from_gray(235));
        let width = lj.size().x + buddy.size().x;
        let left = rect.center().x - width / 2.0;
        let (lj_width, height) = (lj.size().x, lj.size().y);
        painter.galley(pos2(left, title_y - height / 2.0), lj, AMBER);
        painter.galley(pos2(left + lj_width, title_y - height / 2.0), buddy, Color32::WHITE);
        painter.text(pos2(rect.center().x, title_y + 36.0), Align2::CENTER_CENTER, format!("v{}  ·  part of JayBuddies", env!("CARGO_PKG_VERSION")), FontId::monospace(13.0), Color32::from_gray(120));

        let bar = Rect::from_center_size(pos2(rect.center().x, title_y + 84.0), vec2(440.0, 14.0));
        painter.rect_filled(bar, 0.0, Color32::from_gray(26));
        let filled = Rect::from_min_max(bar.min, Pos2::new(bar.left() + bar.width() * progress, bar.bottom()));
        painter.rect_filled(filled, 0.0, AMBER);
        painter.rect_stroke(bar, 0.0, Stroke::new(2.0, AMBER.gamma_multiply(0.6)), StrokeKind::Outside);
        painter.text(pos2(bar.left(), bar.bottom() + 20.0), Align2::LEFT_CENTER, &self.status, FontId::monospace(13.0), Color32::from_gray(190));
        painter.text(pos2(bar.right(), bar.bottom() + 20.0), Align2::RIGHT_CENTER, format!("{:.0}%", progress * 100.0), FontId::monospace(13.0), AMBER);
    }

    fn warming(&self, now: f64) -> bool {
        let elapsed = now - self.started.unwrap_or(now);
        self.done_at.is_some() && elapsed >= MINIMUM
    }

    fn finished(&self, now: f64) -> bool {
        self.warming(now) && self.warm_frames >= 3 && self.done_at.is_some_and(|at| now - at > 0.35)
    }
}

impl eframe::App for Launcher {
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let now = ui.input(|i| i.time);
        let finished = self.finished(now);
        if self.warming(now)
            && let Some(console) = &mut self.console
        {
            console.ui(ui, frame);
            if finished {
                return;
            }
            self.warm_frames += 1;
            self.status = "Preparing the screens".into();
            let ctx = ui.ctx().clone();
            let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("splash")));
            self.draw(&painter, ctx.content_rect(), now);
            ctx.request_repaint();
            return;
        }
        self.started.get_or_insert(now);
        let rect = ui.max_rect();
        self.draw(ui.painter(), rect, now);
        self.advance(now, frame.storage());
        ui.ctx().request_repaint();
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        if let Some(console) = &mut self.console {
            console.save(storage);
        }
    }

    fn auto_save_interval(&self) -> std::time::Duration {
        std::time::Duration::from_secs(5)
    }
}
