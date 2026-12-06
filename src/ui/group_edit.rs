use egui::{Align2, Color32, FontId, Id, Pos2, Rect, Response, RichText, Sense, Stroke, StrokeKind, Ui, Vec2, vec2};

use super::Console;
use crate::screens::{Area, Grid};
use crate::theme::{RED, TEXT};

#[derive(Clone, PartialEq, Debug)]
pub(super) struct GroupEdit {
    screen: usize,
    panels: Vec<usize>,
    originals: Vec<Area>,
    bbox: Area,
    shift: (i16, i16),
    size: (i16, i16),
    drag: Option<(bool, Pos2, (i16, i16))>,
}

fn bounds(areas: &[Area]) -> Area {
    let left = areas.iter().map(|a| a.x).min().unwrap_or(0);
    let top = areas.iter().map(|a| a.y).min().unwrap_or(0);
    let right = areas.iter().map(|a| a.x + a.w).max().unwrap_or(1);
    let bottom = areas.iter().map(|a| a.y + a.h).max().unwrap_or(1);
    Area { x: left, y: top, w: right - left, h: bottom - top }
}

impl GroupEdit {
    fn restore(&self, panels: &mut [crate::screens::Panel]) {
        for (index, area) in self.panels.iter().zip(&self.originals) {
            if let Some(panel) = panels.get_mut(*index) {
                panel.area = *area;
            }
        }
    }

    fn apply(&self, panels: &mut [crate::screens::Panel], grid: Grid) {
        for (index, area) in self.panels.iter().zip(&self.originals) {
            if let (Some(panel), Some(target)) = (panels.get_mut(*index), self.target(*area)) {
                let (x, y) = (target.x.min(grid.columns.saturating_sub(1)), target.y.min(grid.rows.saturating_sub(1)));
                panel.area = Area { x, y, w: target.w.min(grid.columns - x).max(1), h: target.h.min(grid.rows - y).max(1) };
            }
        }
    }

    fn target(&self, area: Area) -> Option<Area> {
        let (w, h) = (self.size.0.max(1) as f32, self.size.1.max(1) as f32);
        let (sx, sy) = (w / self.bbox.w as f32, h / self.bbox.h as f32);
        let x = self.bbox.x as f32 + self.shift.0 as f32 + (area.x - self.bbox.x) as f32 * sx;
        let y = self.bbox.y as f32 + self.shift.1 as f32 + (area.y - self.bbox.y) as f32 * sy;
        let (x, y) = (x.round(), y.round());
        if x < 0.0 || y < 0.0 {
            return None;
        }
        Some(Area { x: x as u8, y: y as u8, w: (area.w as f32 * sx).round().max(1.0) as u8, h: (area.h as f32 * sy).round().max(1.0) as u8 })
    }
}

impl Console {
    pub(super) fn group_layer(&mut self, ui: &mut Ui, area: Rect, cell: Vec2, grid: Grid, background: &Response) {
        let cell_at = |pos: Pos2| -> (i16, i16) { (((pos.x - area.left()) / cell.x).floor() as i16, ((pos.y - area.top()) / cell.y).floor() as i16) };
        let to_rect = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(area.min + vec2(x * cell.x, y * cell.y), vec2(w * cell.x, h * cell.y));
        if let Some(group) = self.group_edit.clone()
            && group.screen != self.current
        {
            group.restore(&mut self.screens[group.screen].panels);
            self.group_edit = None;
        }
        let Some(mut group) = self.group_edit.clone() else {
            if background.drag_started() && !self.screen_locked(self.current) {
                self.band_start = ui.input(|i| i.pointer.press_origin());
            }
            let Some(start) = self.band_start else { return };
            let Some(now) = ui.input(|i| i.pointer.interact_pos()) else { return };
            let band = Rect::from_two_pos(start, now);
            ui.painter().rect(band, crate::theme::round(2.0), RED.gamma_multiply(0.12), Stroke::new(1.5, RED), StrokeKind::Inside);
            if background.drag_stopped() || !ui.input(|i| i.pointer.any_down()) {
                self.band_start = None;
                let (a, b) = (cell_at(band.min), cell_at(band.max));
                let picked: Vec<usize> = self.screens[self.current]
                    .panels
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| {
                        let r = p.area;
                        (r.x as i16) <= b.0 && a.0 < (r.x + r.w) as i16 && (r.y as i16) <= b.1 && a.1 < (r.y + r.h) as i16
                    })
                    .map(|(i, _)| i)
                    .collect();
                if !picked.is_empty() {
                    let areas: Vec<Area> = picked.iter().map(|i| self.screens[self.current].panels[*i].area).collect();
                    let bbox = bounds(&areas);
                    self.group_edit = Some(GroupEdit { screen: self.current, panels: picked, originals: areas, bbox, shift: (0, 0), size: (bbox.w as i16, bbox.h as i16), drag: None });
                    self.message = Ok("Drag the selection to move it, the corner to resize it, then OK".into());
                }
            }
            return;
        };

        let frame = to_rect((group.bbox.x as i16 + group.shift.0) as f32, (group.bbox.y as i16 + group.shift.1) as f32, group.size.0 as f32, group.size.1 as f32);
        let painter = ui.painter_at(area);
        painter.rect(frame, crate::theme::round(4.0), Color32::from_black_alpha(150), Stroke::new(2.0, RED), StrokeKind::Inside);
        for area in &group.originals {
            if let Some(target) = group.target(*area) {
                let r = to_rect(target.x as f32, target.y as f32, target.w as f32, target.h as f32).shrink(3.0);
                painter.rect_stroke(r, crate::theme::round(3.0), Stroke::new(1.0, RED.gamma_multiply(0.8)), StrokeKind::Inside);
            }
        }
        let scale = (group.size.0 as f32 / group.bbox.w as f32 * 100.0, group.size.1 as f32 / group.bbox.h as f32 * 100.0);
        // What it moves and its size, in the middle with OK and Cancel right under it.
        let info = format!("move {:+} {:+} · size {:.0}% x {:.0}%", group.shift.0, group.shift.1, scale.0, scale.1);
        let middle = frame.center().max(area.min + vec2(160.0, 30.0)).min(area.max - vec2(160.0, 30.0));
        let note = painter.text(middle - vec2(0.0, 4.0), Align2::CENTER_BOTTOM, &info, FontId::monospace(13.0), TEXT());
        painter.rect_filled(note.expand(4.0), crate::theme::round(3.0), Color32::from_black_alpha(170));
        painter.text(middle - vec2(0.0, 4.0), Align2::CENTER_BOTTOM, info, FontId::monospace(13.0), TEXT());

        let body = ui.interact(frame, Id::unique(("group-move", self.display)), Sense::drag());
        body.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Selection"));
        let handle = Rect::from_center_size(frame.right_bottom() - vec2(10.0, 10.0), vec2(22.0, 22.0));
        let corner = ui.interact(handle, Id::unique(("group-resize", self.display)), Sense::drag());
        corner.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Selection size"));
        painter.rect_filled(handle, crate::theme::round(3.0), RED);
        for (response, resize, base) in [(&body, false, group.shift), (&corner, true, group.size)] {
            if response.drag_started() {
                group.drag = ui.input(|i| i.pointer.press_origin()).map(|origin| (resize, origin, base));
            }
            if response.dragged()
                && let (Some((is_resize, origin, from)), Some(pos)) = (group.drag, ui.input(|i| i.pointer.interact_pos()))
                && is_resize == resize
            {
                let delta = ((pos.x - origin.x) / cell.x).round() as i16;
                let delta_y = ((pos.y - origin.y) / cell.y).round() as i16;
                if resize {
                    group.size = ((from.0 + delta).max(1), (from.1 + delta_y).max(1));
                } else {
                    group.shift = (from.0 + delta, from.1 + delta_y);
                }
            }
        }
        if !ui.input(|i| i.pointer.any_down()) {
            group.drag = None;
        }
        group.apply(&mut self.screens[self.current].panels, grid);

        let mut decision = None;
        let bar = Rect::from_min_size(middle + vec2(-72.0, 2.0), vec2(150.0, 36.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(bar), |ui| {
            ui.horizontal(|ui| {
                if ui.add(egui::Button::new(RichText::new("OK").size(15.0).strong().color(TEXT())).fill(RED).min_size(vec2(64.0, 34.0))).clicked() {
                    decision = Some(true);
                }
                if ui.add(egui::Button::new(RichText::new("Cancel").size(15.0)).min_size(vec2(76.0, 34.0))).clicked() {
                    decision = Some(false);
                }
            });
        });
        match decision {
            Some(true) => {
                group.restore(&mut self.screens[self.current].panels);
                let screen = &self.screens[self.current];
                let targets: Option<Vec<Area>> = group.originals.iter().map(|area| group.target(*area)).collect();
                let fits = targets.as_ref().is_some_and(|targets| {
                    let others: Vec<Area> = screen.panels.iter().enumerate().filter(|(i, _)| !group.panels.contains(i)).map(|(_, p)| p.area).collect();
                    targets.iter().enumerate().all(|(n, t)| {
                        t.x + t.w <= grid.columns
                            && t.y + t.h <= grid.rows
                            && others.iter().all(|o| !(t.x < o.x + o.w && o.x < t.x + t.w && t.y < o.y + o.h && o.y < t.y + t.h))
                            && targets.iter().enumerate().all(|(m, u)| m == n || !(t.x < u.x + u.w && u.x < t.x + t.w && t.y < u.y + u.h && u.y < t.y + t.h))
                    })
                });
                match (fits, targets) {
                    (true, Some(targets)) => {
                        self.checkpoint();
                        for (index, target) in group.panels.iter().zip(targets) {
                            self.screens[self.current].panels[*index].area = target;
                        }
                        self.group_edit = None;
                        self.message = Ok("Pools moved".into());
                    }
                    _ => {
                        group.apply(&mut self.screens[self.current].panels, grid);
                        self.group_edit = Some(group);
                        self.message = Err("The selection does not fit there: it leaves the grid or covers another window".into());
                    }
                }
            }
            Some(false) => {
                group.restore(&mut self.screens[self.current].panels);
                self.group_edit = None;
                self.message = Ok("Selection cancelled".into());
            }
            None => self.group_edit = Some(group),
        }
    }
}
