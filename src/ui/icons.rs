use egui::{Color32, Id, Painter, Pos2, Rect, RichText, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};

use super::Console;
use crate::show::{BUILTIN_ICONS, Icon, IconImage};
use crate::theme::{ACCENT, DIM, LINE, PANEL2, PANEL3, TEXT};

/// Draws one of the console's own icons inside `rect`.
pub(super) fn draw_builtin(painter: &Painter, rect: Rect, name: &str, colour: Color32) {
    let side = rect.width().min(rect.height());
    let area = Rect::from_center_size(rect.center(), vec2(side, side));
    let s = side / 24.0;
    let at = |x: f32, y: f32| area.min + vec2(x * s, y * s);
    let line = Stroke::new((1.4 * s).max(1.0), colour);
    let thin = Stroke::new((1.0 * s).max(0.8), colour);
    let fill = colour.gamma_multiply(0.35);
    let r = |x0: f32, y0: f32, x1: f32, y1: f32| Rect::from_min_max(at(x0, y0), at(x1, y1));
    let beam = |painter: &Painter, from: Pos2, spread: f32| {
        let to = from.y - 9.0 * s;
        painter.add(Shape::convex_polygon(vec![from + vec2(-1.5 * s, 0.0), from + vec2(1.5 * s, 0.0), pos2(from.x + spread * s, to), pos2(from.x - spread * s, to)], colour.gamma_multiply(0.18), Stroke::NONE));
    };
    // Moving heads: base, yoke and a head whose lens and beam tell them apart.
    let head = |painter: &Painter, lens: f32, spread: f32| {
        painter.rect(r(6.0, 19.5, 18.0, 22.5), 1.0 * s, fill, line, StrokeKind::Middle);
        painter.add(Shape::line(vec![at(7.5, 19.5), at(7.5, 13.0)], line));
        painter.add(Shape::line(vec![at(16.5, 19.5), at(16.5, 13.0)], line));
        painter.add(Shape::line(vec![at(7.5, 19.5), at(16.5, 19.5)], line));
        painter.circle(at(12.0, 13.0), 4.2 * s, fill, line);
        painter.circle(at(12.0, 13.0), lens * s, colour, Stroke::NONE);
        beam(painter, at(12.0, 8.5), spread);
    };
    match name {
        "Spot" => head(painter, 1.6, 3.0),
        "Beam" => head(painter, 0.9, 1.0),
        "Wash" => {
            head(painter, 2.8, 7.0);
            for (x, y) in [(10.6, 11.8), (13.4, 11.8), (10.6, 14.2), (13.4, 14.2)] {
                painter.circle_filled(at(x, y), 0.6 * s, fill);
            }
        }
        "Blinder" | "Brute" => {
            let (columns, rows) = if name == "Blinder" { (4, 2) } else { (3, 3) };
            let frame = if name == "Blinder" { r(2.0, 6.0, 22.0, 18.0) } else { r(3.0, 3.0, 21.0, 21.0) };
            painter.rect(frame, 1.5 * s, fill, line, StrokeKind::Middle);
            let cell = vec2(frame.width() / columns as f32, frame.height() / rows as f32);
            for c in 0..columns {
                for row in 0..rows {
                    let centre = frame.min + vec2((c as f32 + 0.5) * cell.x, (row as f32 + 0.5) * cell.y);
                    painter.circle(centre, cell.x.min(cell.y) * 0.36, colour.gamma_multiply(0.8), thin);
                }
            }
        }
        "COB" => {
            painter.rect(r(3.0, 3.0, 21.0, 21.0), 3.0 * s, fill, line, StrokeKind::Middle);
            painter.circle(at(12.0, 12.0), 6.5 * s, Color32::TRANSPARENT, line);
            painter.circle_filled(at(12.0, 12.0), 4.0 * s, colour);
        }
        "Pixel Bar" => {
            painter.rect(r(1.0, 9.0, 23.0, 15.0), 1.0 * s, fill, line, StrokeKind::Middle);
            for i in 0..8 {
                let x = 2.0 + i as f32 * 2.65;
                painter.rect_filled(r(x + 0.3, 10.3, x + 2.2, 13.7), 0.3 * s, if i % 2 == 0 { colour } else { colour.gamma_multiply(0.5) });
            }
        }
        "Strobe" => {
            painter.rect(r(2.0, 6.0, 22.0, 18.0), 1.5 * s, fill, line, StrokeKind::Middle);
            painter.add(Shape::line(vec![at(13.5, 7.5), at(9.5, 12.5), at(13.0, 12.5), at(10.0, 16.5)], Stroke::new(1.8 * s, colour)));
        }
        "Par" => {
            painter.add(Shape::convex_polygon(vec![at(4.0, 8.0), at(16.0, 6.0), at(16.0, 18.0), at(4.0, 16.0)], fill, line));
            painter.add(Shape::ellipse_filled(at(16.0, 12.0), vec2(2.2 * s, 6.0 * s), colour));
            painter.add(Shape::line(vec![at(10.0, 18.0), at(10.0, 21.0)], line));
            painter.add(Shape::line(vec![at(6.0, 21.0), at(14.0, 21.0)], line));
        }
        "Fresnel" => {
            painter.circle(at(12.0, 12.0), 9.0 * s, fill, line);
            for radius in [6.5, 4.0, 1.6] {
                painter.circle_stroke(at(12.0, 12.0), radius * s, thin);
            }
        }
        "Profile" => {
            painter.rect(r(2.0, 9.0, 11.0, 15.0), 1.0 * s, fill, line, StrokeKind::Middle);
            painter.rect(r(11.0, 10.0, 19.0, 14.0), 0.5 * s, fill, line, StrokeKind::Middle);
            painter.add(Shape::convex_polygon(vec![at(19.0, 9.0), at(22.0, 8.0), at(22.0, 16.0), at(19.0, 15.0)], colour, Stroke::NONE));
            for x in [5.0, 8.0] {
                painter.add(Shape::line(vec![at(x, 7.0), at(x, 9.0)], line));
            }
        }
        "Laser" => {
            painter.rect(r(2.0, 14.0, 12.0, 21.0), 1.0 * s, fill, line, StrokeKind::Middle);
            for end in [(22.0, 3.0), (22.0, 7.0), (22.0, 11.0), (18.0, 2.0)] {
                painter.add(Shape::line(vec![at(11.0, 16.0), at(end.0, end.1)], thin));
            }
            painter.circle_filled(at(11.0, 16.0), 1.0 * s, colour);
        }
        "Hazer" => {
            painter.rect(r(2.0, 13.0, 13.0, 21.0), 1.0 * s, fill, line, StrokeKind::Middle);
            for (x, y, radius) in [(15.0, 11.0, 2.5), (18.5, 8.5, 3.0), (20.0, 4.5, 2.2), (16.0, 5.0, 1.8)] {
                painter.circle(at(x, y), radius * s, colour.gamma_multiply(0.25), thin);
            }
        }
        _ => {
            painter.circle(at(12.0, 10.0), 6.0 * s, fill, line);
            painter.rect(r(9.0, 16.0, 15.0, 20.0), 1.0 * s, fill, line, StrokeKind::Middle);
            painter.add(Shape::line(vec![at(10.0, 21.5), at(14.0, 21.5)], line));
        }
    }
}

impl Console {
    /// Paints icon `number` of the pool in `rect`; false when there is no such icon.
    pub(super) fn paint_icon(&self, ui: &Ui, painter: &Painter, rect: Rect, number: u16, colour: Color32) -> bool {
        let Some(icon) = self.show.icons.get(&number) else { return false };
        paint(ui, painter, rect, icon, colour);
        true
    }

    /// The icon shown for a fixture: its own, or the one of a group it is in.
    pub(super) fn fixture_icon(&self, id: u32) -> Option<u16> {
        let parent = self.show.fixture(id).and_then(|f| f.typed.as_ref()).and_then(|t| t.parent);
        let own = |id: u32| self.show.icon_links.get(&format!("fixture/{id}")).copied();
        own(id)
            .or_else(|| parent.and_then(own))
            .or_else(|| self.show.pool_groups.iter().filter(|(_, g)| g.fixtures.contains(&id) || parent.is_some_and(|p| g.fixtures.contains(&p))).find_map(|(n, _)| self.show.icon_links.get(&format!("groups/{n}")).copied()))
            .filter(|n| self.show.icons.contains_key(n))
    }

    /// Gives icon `number` to every key ("fixture/5", "groups/2", "preset4/1"…).
    pub(super) fn link_icon(&mut self, number: u16, keys: &[String]) -> Result<String, String> {
        if !self.show.icons.contains_key(&number) {
            return Err(format!("Icon {number} is empty"));
        }
        if keys.is_empty() {
            return Err("Nothing to give the icon to".into());
        }
        self.checkpoint();
        for key in keys {
            self.show.icon_links.insert(key.clone(), number);
        }
        let name = &self.show.icons[&number].name;
        Ok(if keys.len() == 1 { format!("Icon {number} \"{name}\" on {}", key_name(&keys[0])) } else { format!("Icon {number} \"{name}\" on {} items", keys.len()) })
    }

    /// Picking the picture of icon place `number`: a console drawing or an imported PNG or SVG.
    pub(super) fn icon_picker_dialog(&mut self, ctx: &egui::Context) {
        let Some(number) = self.icon_picker else { return };
        let current = self.show.icons.get(&number).cloned();
        let mut chosen: Option<Option<Icon>> = None;
        let mut close = false;
        let mut import = false;
        let modal = egui::Modal::new(Id::unique("icon-picker")).show(ctx, |ui| {
            ui.set_width(640.0);
            ui.horizontal(|ui| {
                let title = current.as_ref().map_or(format!("Icon {number}"), |i| format!("Icon {number} · {}", i.name));
                ui.label(RichText::new(title).size(18.0).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    close = super::close_x(ui);
                    if current.is_some() && ui.add(egui::Button::new(RichText::new("Delete icon").size(14.0).color(TEXT())).fill(crate::theme::RED).min_size(vec2(110.0, 44.0))).clicked() {
                        chosen = Some(None);
                    }
                });
            });
            ui.add_space(4.0);
            ui.label(RichText::new("DEFAULT ICONS").monospace().size(11.0).color(DIM()));
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                for name in BUILTIN_ICONS {
                    let on = current.as_ref().and_then(|i| i.builtin.as_deref()) == Some(name);
                    let (rect, response) = ui.allocate_exact_size(vec2(82.0, 82.0), Sense::click());
                    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Icon {name}")));
                    let hot = response.hovered();
                    ui.painter().rect(rect, crate::theme::round(6.0), if on { PANEL3() } else { PANEL2() }, Stroke::new(if on { 2.0 } else { 1.0 }, if on || hot { ACCENT } else { LINE() }), StrokeKind::Inside);
                    draw_builtin(ui.painter(), Rect::from_min_max(rect.min + vec2(14.0, 6.0), rect.max - vec2(14.0, 20.0)), name, TEXT());
                    ui.painter().text(rect.center_bottom() - vec2(0.0, 5.0), egui::Align2::CENTER_BOTTOM, name, egui::FontId::proportional(11.0), if on { ACCENT } else { DIM() });
                    if response.clicked() {
                        // A name the user gave stays; a default one follows the drawing.
                        let renamed = current.as_ref().filter(|i| i.image.is_none() && i.builtin.as_deref() != Some(i.name.as_str()));
                        let name_text = renamed.map_or(name.to_string(), |i| i.name.clone());
                        chosen = Some(Some(Icon { name: name_text, builtin: Some(name.to_string()), image: None }));
                    }
                }
            });
            ui.add_space(8.0);
            ui.separator();
            ui.horizontal(|ui| {
                if let Some(image) = current.as_ref().and_then(|i| i.image.as_ref()) {
                    let (rect, _) = ui.allocate_exact_size(vec2(64.0, 64.0), Sense::hover());
                    ui.painter().rect_filled(rect, crate::theme::round(4.0), PANEL2());
                    egui::Image::from_bytes(image.uri(), image.data.clone()).paint_at(ui, rect.shrink(4.0));
                    ui.label(RichText::new(&image.path).size(12.0).color(DIM()));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let button = ui.add_enabled(cfg!(not(target_arch = "wasm32")), egui::Button::new(RichText::new("Import PNG / SVG…").size(15.0)).min_size(vec2(180.0, 48.0)));
                    if button.clicked() {
                        import = true;
                    }
                });
            });
        });
        if import {
            self.import_icon(number);
            return;
        }
        if let Some(choice) = chosen {
            self.checkpoint();
            match choice {
                Some(icon) => {
                    self.message = Ok(format!("Icon {number}: {}", icon.name));
                    self.show.icons.insert(number, icon);
                }
                None => {
                    self.show.icons.remove(&number);
                    self.show.icon_links.retain(|_, n| *n != number);
                    self.message = Ok(format!("Icon {number} deleted"));
                }
            }
            self.icon_picker = None;
        } else if close || modal.should_close() {
            self.icon_picker = None;
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn import_icon(&mut self, number: u16) {
        let Some(path) = rfd::FileDialog::new().set_title("Import icon").add_filter("Icon picture", &["png", "svg"]).pick_file() else { return };
        match std::fs::read(&path) {
            Ok(data) => {
                self.checkpoint();
                let name = path.file_stem().map_or("Icon".into(), |s| s.to_string_lossy().to_string());
                let image = IconImage::new(path.to_string_lossy().to_string(), data);
                self.show.icons.insert(number, Icon { name: name.clone(), builtin: None, image: Some(image) });
                self.message = Ok(format!("Icon {number}: {name} imported and kept in the show"));
                self.icon_picker = None;
            }
            Err(error) => self.message = Err(format!("Could not read {}: {error}", path.display())),
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn import_icon(&mut self, _number: u16) {
        self.message = Err("Importing icons works in the desktop console".into());
    }
}

/// Paints `icon` in `rect`: its drawing or its picture.
pub(super) fn paint(ui: &Ui, painter: &Painter, rect: Rect, icon: &Icon, colour: Color32) {
    if let Some(image) = &icon.image {
        let side = rect.width().min(rect.height());
        let square = Rect::from_center_size(rect.center(), vec2(side, side));
        if painter.clip_rect().intersects(square) {
            egui::Image::from_bytes(image.uri(), image.data.clone()).maintain_aspect_ratio(true).paint_at(ui, square);
        }
    } else if let Some(name) = &icon.builtin {
        draw_builtin(painter, rect, name, colour);
    }
}

fn key_name(key: &str) -> String {
    let (pool, number) = key.split_once('/').unwrap_or((key, ""));
    let pool = match pool {
        "fixture" => "Fixture".to_string(),
        "groups" => "Group".to_string(),
        "effects" => "Fx".to_string(),
        "views" => "View".to_string(),
        "actions" => "Action".to_string(),
        "stages" => "Stage".to_string(),
        other => other.strip_prefix("preset").map_or(other.to_string(), |n| format!("Preset {n}.")),
    };
    if pool.ends_with('.') { format!("{pool}{number}") } else { format!("{pool} {number}") }
}
