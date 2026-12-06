use egui::{Align2, CornerRadius, FontId, Id, Rect, RichText, Sense, Stroke, StrokeKind, pos2, vec2};

use super::Console;
use crate::screens::{Page, PoolKind};
use crate::theme::{BG, DIM, LINE, PANEL, PANEL2, PANEL3, TEXT};

const PAGE_ROWS: f32 = 8.0;
const TILE: egui::Vec2 = vec2(170.0, 60.0);

impl Console {
    pub(super) fn go_page(&mut self, number: u16) {
        if number == 0 {
            return;
        }
        self.sync_page();
        let created = !self.pages.contains_key(&number);
        self.pages.entry(number).or_insert_with(|| Page::new(number));
        self.page = number;
        self.screens = self.device_screens();
        self.current = 0;
        self.drag = None;
        self.menu = None;
        self.moving = None;
        self.message = Ok(if created { format!("Page {number} created") } else { format!("Page {number}") });
    }

    pub(super) fn remove_page(&mut self, number: u16) -> Result<(), String> {
        if number == self.page {
            return Err("Go to another page before deleting this one".into());
        }
        self.pages.remove(&number);
        Ok(())
    }

    pub(super) fn copy_page(&mut self, from: u16, to: u16, moving: bool) {
        self.sync_page();
        let Some(mut page) = self.pages.get(&from).cloned() else { return };
        page.name = format!("Page {to}");
        let previous = self.pages.insert(to, page);
        if moving {
            match previous {
                Some(previous) => {
                    self.pages.insert(from, previous);
                }
                None => {
                    self.pages.remove(&from);
                }
            }
            if self.page == from {
                self.page = to;
            } else if self.page == to {
                self.page = from;
            }
        }
        self.screens = self.device_screens();
    }

    pub(super) fn pages_drawer(&mut self, ctx: &egui::Context) {
        if !self.pages_open {
            return;
        }
        let anchor = self.pages_button;
        let tint = self.pool_colour(PoolKind::Pages);
        let frame = egui::Frame::new()
            .fill(PANEL())
            .stroke(Stroke::new(1.0, tint))
            .corner_radius(CornerRadius { nw: 8, ne: 8, sw: 8, se: 0 })
            .inner_margin(egui::Margin::same(12));
        let mut chosen = None;
        let pivot = pos2(anchor.left() - 6.0, self.drawer_bottom(anchor));
        let shown = Self::drawer_area(ctx, "pages-drawer", pivot).show(ctx, |ui| {
            super::unclip(ui);
            frame.show(ui, |ui| super::steady(ui, "pages", |ui| {
                let spacing = 6.0;
                ui.set_width(TILE.x + spacing);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("PAGES").monospace().color(tint));
                    ui.label(RichText::new(format!("on page {}", self.page)).color(DIM()));
                });
                egui::ScrollArea::vertical().id_salt("pages-pool").max_height(PAGE_ROWS * (TILE.y + spacing)).min_scrolled_height(PAGE_ROWS * (TILE.y + spacing)).show(ui, |ui| {
                    egui::Grid::new("pages-grid").spacing(vec2(spacing, spacing)).show(ui, |ui| {
                        for number in 1..=crate::show::POOL_SIZE {
                            let (rect, response) = ui.allocate_exact_size(TILE, Sense::click());
                            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Go to page {number}")));
                            if ui.is_rect_visible(rect) {
                                self.page_tile(ui.painter(), rect, number, response.hovered());
                            }
                            if response.clicked() {
                                chosen = Some(number);
                            }
                            ui.end_row();
                        }
                    });
                });
            }));
        });
        Self::fit_drawer(ctx, &shown.response, pivot);
        let tab = Rect::from_min_max(pos2(anchor.left() - 7.0, anchor.top() + 8.0), pos2(anchor.left(), anchor.bottom()));
        ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, Id::unique("pages-tab"))).rect_filled(tab, crate::theme::round(0.0), tint);
        if let Some(number) = chosen {
            if self.function == Some(super::programmer::Function::Delete) && self.pages.contains_key(&number) {
                self.checkpoint();
                if number == self.page {
                    self.pages.insert(number, crate::screens::Page::new(number));
                    self.screens = self.pages[&number].screens.clone();
                } else {
                    self.pages.remove(&number);
                }
                self.function = None;
                self.message = Ok(format!("Page {number} deleted"));
            } else {
                self.go_page(number);
            }
        }
    }

    fn page_tile(&self, painter: &egui::Painter, rect: Rect, number: u16, hovered: bool) {
        let tint = self.pool_colour(PoolKind::Pages);
        match self.pages.get(&number) {
            Some(page) => {
                let current = number == self.page;
                let fill = if current { tint.gamma_multiply(0.35) } else if hovered { PANEL3() } else { PANEL2() };
                painter.rect(rect, crate::theme::round(4.0), fill, Stroke::new(if current { 2.0 } else { 1.0 }, if current { tint } else { LINE() }), StrokeKind::Inside);
                painter.text(rect.left_top() + vec2(6.0, 4.0), Align2::LEFT_TOP, number.to_string(), FontId::monospace(10.0), DIM());
                painter.text(rect.left_bottom() + vec2(6.0, -6.0), Align2::LEFT_BOTTOM, &page.name, FontId::proportional(13.0), TEXT());
            }
            None => {
                painter.rect(rect, crate::theme::round(4.0), if hovered { PANEL2() } else { BG() }, Stroke::new(1.0, egui::Color32::from_gray(40)), StrokeKind::Inside);
                painter.text(rect.left_top() + vec2(6.0, 4.0), Align2::LEFT_TOP, number.to_string(), FontId::monospace(10.0), DIM().gamma_multiply(0.6));
            }
        }
    }
}
