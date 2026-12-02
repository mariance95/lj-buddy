use std::collections::BTreeMap;

use egui::{Align2, Color32, FontId, Id, Rect, RichText, Sense, Stroke, StrokeKind, vec2};

use super::Console;
use super::pools::{draw_style, pool_name, style_key};
use super::setup::big_button;
use crate::screens::{FaderScreen, Page};
use crate::show::{Line, Show};
use crate::theme::{ACCENT, BG, DIM, LINE};

pub(super) struct Snapshot {
    show: Show,
    pages: BTreeMap<u16, Page>,
    fader_screens: Vec<FaderScreen>,
}

pub(super) const PALETTE: [[u8; 3]; 8] =
    [[255, 255, 255], [255, 64, 64], [255, 176, 0], [255, 230, 80], [40, 220, 120], [92, 203, 255], [64, 110, 255], [255, 70, 200]];
const WIDTHS: [(&str, f32); 3] = [("Thin", 3.0), ("Medium", 7.0), ("Thick", 14.0)];

impl Console {
    pub(super) fn checkpoint(&mut self) {
        self.sync_page();
        self.undo.push(Snapshot { show: self.show.clone(), pages: self.pages.clone(), fader_screens: self.fader_screens.clone() });
        let keep = self.settings.back.max(1) as usize;
        while self.undo.len() > keep {
            self.undo.remove(0);
        }
    }

    pub(super) fn back(&mut self) {
        let Some(snapshot) = self.undo.pop() else {
            self.message = Err("Nothing to go back to".into());
            return;
        };
        let selection = std::mem::take(&mut self.show.selection);
        self.show = snapshot.show;
        self.show.selection = selection;
        self.pages = snapshot.pages;
        self.fader_screens = snapshot.fader_screens;
        self.screens = self.pages.entry(self.page).or_insert_with(|| Page::new(self.page)).screens.clone();
        if self.effect_edit.is_some_and(|id| self.show.effect(id).is_none()) {
            self.effect_edit = None;
        }
        self.message = Ok(format!("Back! ({} more steps)", self.undo.len()));
    }

    pub(super) fn style_dialog(&mut self, ctx: &egui::Context) {
        let Some((kind, number)) = self.style_editor else { return };
        let key = style_key(kind, number);
        let mut drawing = self.show.styles.get(&key).cloned().unwrap_or_default();
        let before = drawing.clone();
        let mut close = false;
        let modal = egui::Modal::new(Id::unique("style")).show(ctx, |ui| super::steady(ui, "style", |ui| {
            ui.set_width(420.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("Style for {} {number}", pool_name(kind))).size(18.0).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let response = ui.add(egui::Button::new(RichText::new("X").size(18.0).strong().color(crate::theme::TEXT)).fill(crate::theme::RED).min_size(vec2(48.0, 44.0)));
                    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Close"));
                    close = response.clicked();
                });
            });
            let (canvas, response) = ui.allocate_exact_size(vec2(400.0, 400.0), Sense::click_and_drag());
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, "Style canvas"));
            ui.painter().rect(canvas, 4.0, BG, Stroke::new(1.0, LINE), StrokeKind::Inside);
            let at = |pos: egui::Pos2| (((pos.x - canvas.left()) / canvas.width()).clamp(0.0, 1.0), ((pos.y - canvas.top()) / canvas.height()).clamp(0.0, 1.0));
            if let Some(pos) = response.interact_pointer_pos() {
                if response.drag_started() || (response.clicked() && !response.dragged()) {
                    drawing.lines.push(Line { colour: PALETTE[self.style_colour], width: self.style_width, points: vec![at(pos)] });
                } else if response.dragged()
                    && let Some(line) = drawing.lines.last_mut()
                {
                    let point = at(pos);
                    if line.points.last().is_none_or(|&(x, y)| (x - point.0).abs() + (y - point.1).abs() > 0.004) {
                        line.points.push(point);
                    }
                }
            }
            draw_style(&ui.painter().with_clip_rect(canvas), canvas, &drawing);
            ui.horizontal(|ui| {
                for (index, colour) in PALETTE.iter().enumerate() {
                    let (rect, swatch) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::click());
                    swatch.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Colour {}", index + 1)));
                    let selected = self.style_colour == index;
                    ui.painter().rect(rect, 4.0, Color32::from_rgb(colour[0], colour[1], colour[2]), Stroke::new(if selected { 3.0 } else { 1.0 }, if selected { ACCENT } else { LINE }), StrokeKind::Inside);
                    if swatch.clicked() {
                        self.style_colour = index;
                    }
                }
            });
            ui.horizontal(|ui| {
                for (name, width) in WIDTHS {
                    if ui.add(egui::Button::selectable(self.style_width == width, RichText::new(name).size(15.0)).min_size(vec2(90.0, 44.0))).clicked() {
                        self.style_width = width;
                    }
                }
                if big_button(ui, "Clear", vec2(90.0, 44.0)).clicked() {
                    drawing.lines.clear();
                }
            });
            let preview = Rect::from_min_size(ui.cursor().min, vec2(60.0, 60.0));
            ui.allocate_rect(preview, Sense::hover());
            ui.painter().rect_filled(preview, 4.0, crate::theme::PANEL2);
            draw_style(&ui.painter().with_clip_rect(preview), preview, &drawing);
            ui.painter().text(preview.right_center() + vec2(10.0, 0.0), Align2::LEFT_CENTER, "Shown in the pool when the grid is square or 8x16 or smaller", FontId::proportional(12.0), DIM);
        }));
        if drawing != before {
            if drawing.lines.is_empty() {
                self.show.styles.remove(&key);
            } else {
                self.show.styles.insert(key, drawing);
            }
        }
        if close || modal.should_close() {
            self.style_editor = None;
        }
    }
}
