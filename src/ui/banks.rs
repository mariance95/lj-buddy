use egui::{Align2, Color32, FontId, Id, Rect, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use super::setup::big_button;
use super::{Console, Main, Menu, Target};
use crate::playback::Assignment;
use crate::screens::{FaderScreen, first_index};
use crate::theme::{ACCENT, BG, DIM, GREEN, LINE, PANEL, PANEL2, PANEL3, TEXT, INK};

const BANK_BUTTON: egui::Vec2 = vec2(84.0, super::SCREEN_BUTTON);
const GAP: f32 = 10.0;

impl Console {
    pub(super) fn bank_name(&self, screen: usize) -> String {
        if let Some(name) = self.bank_names.get(&screen) {
            return name.clone();
        }
        let faders = matches!(self.fader_screens.get(screen), Some(FaderScreen::Faders { .. }));
        let count = self.fader_screens[..=screen.min(self.fader_screens.len().saturating_sub(1))].iter().filter(|s| matches!(s, FaderScreen::Faders { .. }) == faders).count();
        format!("{} {count}", if faders { "Fader" } else { "Buttons" })
    }

    fn bank_label(&self, index: u32) -> String {
        format!("{}.{index}", self.page)
    }

    fn bank_icon(painter: &egui::Painter, area: Rect, bank: FaderScreen, colour: Color32) {
        match bank {
            FaderScreen::Faders { .. } => {
                for (index, knob) in [0.35, 0.7, 0.5].into_iter().enumerate() {
                    let x = area.left() + area.width() * (0.2 + index as f32 * 0.3);
                    painter.line_segment([pos2(x, area.top()), pos2(x, area.bottom())], Stroke::new(1.5, colour.gamma_multiply(0.6)));
                    let y = area.top() + area.height() * knob;
                    painter.rect_filled(Rect::from_center_size(pos2(x, y), vec2(area.width() * 0.24, 4.0)), crate::theme::round(1.0), colour);
                }
            }
            FaderScreen::Buttons { .. } => {
                let square = Rect::from_center_size(area.center(), vec2(area.height(), area.height()) * 0.9);
                painter.rect_filled(square.translate(vec2(1.5, 1.5)), crate::theme::round(3.0), Color32::from_black_alpha(200));
                painter.rect(square, crate::theme::round(3.0), colour.gamma_multiply(0.35), Stroke::new(1.0, colour), StrokeKind::Inside);
                let shine = Rect::from_min_max(square.min + vec2(2.0, 2.0), pos2(square.max.x - 2.0, square.center().y));
                painter.rect_filled(shine, crate::theme::round(2.0), Color32::from_white_alpha(40));
            }
        }
    }

    pub(super) fn bank_buttons(&mut self, ui: &mut Ui) {
        for screen in 0..self.fader_screens.len() {
            if screen >= self.fader_screens.len() {
                break;
            }
            let bank = self.fader_screens[screen];
            let (whole, response) = ui.allocate_exact_size(BANK_BUTTON + vec2(0.0, 18.0), Sense::click());
            let rect = Rect::from_min_size(whole.min, BANK_BUTTON);
            let label = Rect::from_min_max(pos2(whole.left(), rect.bottom() + 2.0), whole.max);
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Fader screen {}", screen + 1)));
            if self.long_press(ui, &response, Target::Bank(screen)) || response.secondary_clicked() {
                self.menu = Some(Menu { target: Target::Bank(screen), anchor: rect });
            }
            if response.clicked() {
                if self.long_pressed {
                    self.long_pressed = false;
                } else if self.function == Some(super::programmer::Function::Label) {
                    self.function = None;
                    self.entry = Some(super::setup::Entry::letters(super::setup::Field::BankName(screen), format!("Name for fader screen {}", screen + 1), self.bank_name(screen)));
                } else if self.function == Some(super::programmer::Function::Delete) {
                    self.checkpoint();
                    self.fader_screens.remove(screen);
                    self.main = Main::Grid;
                    self.function = None;
                    self.message = Ok(format!("Fader screen {} deleted", screen + 1));
                    return;
                } else if let Some(source) = self.bank_moving.take() {
                    self.fader_screens.swap(source, screen);
                    self.main = Main::Bank(screen);
                } else {
                    self.main = Main::Bank(screen);
                    self.setup_open = false;
                }
            }
            let active = self.main == Main::Bank(screen) && !self.setup_open;
            let painter = ui.painter();
            let border = if self.bank_moving == Some(screen) {
                Stroke::new(2.0, crate::theme::ERROR)
            } else if active {
                Stroke::new(2.0, ACCENT)
            } else {
                Stroke::new(1.0, LINE())
            };
            painter.rect(rect, crate::theme::round(6.0), if active { PANEL3() } else { PANEL2() }, border, StrokeKind::Inside);
            let ink = if active { ACCENT } else { TEXT() };
            let icon = Rect::from_center_size(pos2(rect.left() + 18.0, rect.center().y), vec2(20.0, 20.0));
            Self::bank_icon(painter, icon, bank, ink);
            let first = first_index(&self.fader_screens, screen);
            let range = format!("{first}-{}", first + bank.count() - 1);
            painter.text(pos2(rect.left() + 34.0, rect.center().y), Align2::LEFT_CENTER, range, FontId::monospace(12.0), ink);
            painter.rect(label, crate::theme::round(3.0), if active { PANEL3() } else { PANEL() }, Stroke::new(1.0, if active { ACCENT.gamma_multiply(0.6) } else { LINE() }), StrokeKind::Inside);
            painter.with_clip_rect(label).text(label.center(), Align2::CENTER_CENTER, self.bank_name(screen), FontId::proportional(10.0), if active { ACCENT } else { DIM() });
        }
        let (rect, response) = ui.allocate_exact_size(vec2(44.0, BANK_BUTTON.y), Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Add fader screen"));
        ui.painter().rect(rect, crate::theme::round(6.0), if response.hovered() { PANEL3() } else { BG() }, Stroke::new(1.0, LINE()), StrokeKind::Inside);
        ui.painter().text(rect.center(), Align2::CENTER_CENTER, "+", FontId::proportional(24.0), DIM());
        if response.clicked() {
            self.menu = Some(Menu { target: Target::AddBank, anchor: rect });
        }
    }

    pub(super) fn bank_action(&mut self, screen: usize, action: &str) {
        match action {
            "Faders" => {
                self.fader_screens.push(FaderScreen::faders());
                self.main = Main::Bank(self.fader_screens.len() - 1);
            }
            "Buttons" => {
                self.fader_screens.push(FaderScreen::buttons());
                self.main = Main::Bank(self.fader_screens.len() - 1);
            }
            "Edit" => self.bank_editor = Some(screen),
            "Copy" => {
                let copy = self.fader_screens[screen];
                self.fader_screens.insert(screen + 1, copy);
            }
            "Move" => {
                self.bank_moving = Some(screen);
                self.message = Ok("Tap the fader screen to swap with".into());
            }
            "Delete" => {
                self.fader_screens.remove(screen);
                self.main = Main::Grid;
            }
            _ => {}
        }
        self.setup_open = false;
    }

    pub(super) fn bank_view(&mut self, ui: &mut Ui, screen: usize) {
        let Some(&bank) = self.fader_screens.get(screen) else {
            self.main = Main::Grid;
            return;
        };
        let area = ui.available_rect_before_wrap();
        ui.allocate_rect(area, Sense::hover());
        ui.painter().rect_filled(area, crate::theme::round(6.0), BG());
        let first = first_index(&self.fader_screens, screen);
        match bank {
            FaderScreen::Faders { count } => self.faders(ui, area, first, count),
            FaderScreen::Buttons { groups, per_group } => self.button_groups(ui, area, first, groups, per_group),
        }
    }

    /// The fader screen a Faders or Buttons window shows.
    pub(super) fn playback_screen(&self, view: crate::screens::View, option: u16) -> Option<usize> {
        if option > 0 && (option as usize) <= self.fader_screens.len() {
            return Some(option as usize - 1);
        }
        let faders = view == crate::screens::View::PlaybackFaders;
        self.fader_screens.iter().position(|s| matches!(s, FaderScreen::Faders { .. }) == faders).or((!self.fader_screens.is_empty()).then_some(0))
    }

    /// A Faders or Buttons window: its screen drawn at the window's scale.
    pub(super) fn playback_window(&mut self, ui: &mut Ui, index: usize, view: crate::screens::View, option: u16, scale: u16) {
        let rect = ui.available_rect_before_wrap();
        ui.allocate_rect(rect, Sense::hover());
        let Some(screen) = self.playback_screen(view, option) else {
            ui.painter().text(rect.center(), Align2::CENTER_CENTER, "No playback screens yet", FontId::proportional(13.0), DIM());
            return;
        };
        let bank = self.fader_screens[screen];
        let first = first_index(&self.fader_screens, screen);
        let scale = playback_scale(scale);
        let inner = Rect::from_min_size(rect.min, rect.size() / scale);
        let ctx = ui.ctx().clone();
        let salt = 1 + self.current * 100 + index;
        let area = egui::Area::new(Id::unique(("playback-window", self.display, salt))).order(egui::Order::Middle).fixed_pos(rect.min).constrain(false).show(&ctx, |ui| {
            ui.set_clip_rect(inner);
            ui.painter().rect_filled(inner, crate::theme::round(6.0), BG());
            self.bank_salt = salt;
            match bank {
                FaderScreen::Faders { count } => self.faders(ui, inner, first, count),
                FaderScreen::Buttons { groups, per_group } => self.button_groups(ui, inner, first, groups, per_group),
            }
            self.bank_salt = 0;
        });
        ctx.set_transform_layer(area.response.layer_id, egui::emath::TSTransform::new(rect.min.to_vec2() * (1.0 - scale), scale));
    }

    /// The yellow title button of a Faders or Buttons window: lists the playback screens.
    pub(super) fn playback_selector(&mut self, ui: &mut Ui, id: Id, rect: Rect, index: usize, view: crate::screens::View, option: u16) {
        let current = self.playback_screen(view, option);
        let text = current.map_or("No screens".to_string(), |s| self.bank_name(s));
        let response = ui.interact(rect, id.with("playback-selector"), Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Playback screen {text}")));
        ui.painter().rect(rect, crate::theme::round(4.0), ACCENT, Stroke::new(1.0, ACCENT), StrokeKind::Inside);
        let drawn = ui.painter().with_clip_rect(rect).text(rect.center() - egui::vec2(6.0, 0.0), Align2::CENTER_CENTER, text.clone(), FontId::proportional(13.0), INK);
        super::caret(ui.painter(), egui::pos2(drawn.right() + 8.0, rect.center().y), BG());
        let choices: Vec<String> = (0..self.fader_screens.len()).map(|screen| self.bank_name(screen)).collect();
        let chosen = super::hold_menu(ui, &response, &choices, current, 200.0);
        if let Some(screen) = chosen
            && let Some(panel) = self.screens[self.current].panels.get_mut(index)
        {
            panel.option = screen as u16 + 1;
        }
    }

    fn faders(&mut self, ui: &mut Ui, area: Rect, first: u32, count: u8) {
        let group = FaderScreen::FADER_GROUP as usize;
        let groups = (count as usize).div_ceil(group);
        let width = (area.width() - GAP * (groups as f32 + 1.0)) / groups as f32;
        for g in 0..groups {
            let frame = Rect::from_min_size(pos2(area.left() + GAP + g as f32 * (width + GAP), area.top() + GAP), vec2(width, area.height() - 2.0 * GAP));
            ui.painter().rect(frame, crate::theme::round(6.0), PANEL(), Stroke::new(1.0, LINE()), StrokeKind::Inside);
            let column = (frame.width() - 8.0) / group as f32;
            for f in 0..group {
                let offset = g * group + f;
                if offset >= count as usize {
                    break;
                }
                let index = first + offset as u32;
                let lane = Rect::from_min_size(pos2(frame.left() + 4.0 + f as f32 * column, frame.top() + 4.0), vec2(column, frame.height() - 8.0)).shrink2(vec2(4.0, 0.0));
                self.fader(ui, lane, index);
            }
        }
    }

    fn exec_summary(&self, index: u32) -> (bool, String, String, String, String) {
        let page = self.page;
        let executor = self.executor(page, index);
        let empty = executor.assignment == Assignment::Empty;
        let number = match executor.assignment {
            Assignment::Sequence(id) => id.to_string(),
            Assignment::Effect(id) => format!("FX{id}"),
            Assignment::Group(id) => format!("G{id}"),
            Assignment::MSpeed(number) => format!("MS{number}"),
            _ => String::new(),
        };
        let state = self.exec_state(page, index);
        let cue = match executor.assignment {
            Assignment::Sequence(id) => self.show.sequences.get(&id).map_or(String::new(), |s| match s.cues.get(state.cue) {
                Some(cue) if state.shown() => format!("{} {}", cue.number, cue.name),
                _ => format!("{} Cue{}", s.cues.len(), if s.cues.len() == 1 { "" } else { "s" }),
            }),
            _ => String::new(),
        };
        (empty, executor.priority.short().to_string(), number, self.exec_name(page, index), cue)
    }

    fn exec_header(&mut self, ui: &mut Ui, rect: Rect, index: u32) {
        let page = self.page;
        let label = self.bank_label(index);
        let response = ui.interact(rect, Id::unique(("exec-header", self.display, self.bank_salt, index)), Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Exec {label} header")));
        if response.secondary_clicked() || self.long_press(ui, &response, Target::Exec(index, 8)) {
            self.open_exec_cues(page, index);
        }
        if response.clicked() {
            if self.long_pressed {
                self.long_pressed = false;
            } else if !self.exec_function(index) && !self.refuse(self.exec_locked(page, index), format!("Exec {page}.{index}")) {
                self.open_exec_editor(page, index, None);
            }
        }
        if self.exec_locked(page, index) && !self.global_locked() {
            super::locks::lock_icon(ui.painter(), rect.left_bottom() + vec2(9.0, -9.0), 11.0, super::locks::LOCK);
        }
        let (empty, priority, number, name, cue) = self.exec_summary(index);
        let shown = self.exec_state(page, index).shown();
        let painter = ui.painter();
        let (fill, ink) = if empty {
            (Color32::from_gray(44), Color32::from_gray(120))
        } else if shown {
            (GREEN, BG())
        } else {
            (PANEL3(), TEXT())
        };
        painter.rect(rect, crate::theme::round(4.0), fill, Stroke::new(1.0, if empty { LINE() } else { ACCENT }), StrokeKind::Inside);
        painter.text(rect.left_top() + vec2(4.0, 3.0), Align2::LEFT_TOP, index.to_string(), FontId::monospace(10.0), ink);
        if empty {
            return;
        }
        painter.text(rect.center_top() + vec2(0.0, 2.0), Align2::CENTER_TOP, &priority, FontId::monospace(11.0), ink);
        painter.text(rect.right_top() + vec2(-4.0, 3.0), Align2::RIGHT_TOP, &number, FontId::monospace(10.0), ink);
        painter.with_clip_rect(rect).text(pos2(rect.center().x, rect.top() + 24.0), Align2::CENTER_CENTER, &name, FontId::proportional(13.0), ink);
        let cue_box = Rect::from_min_max(pos2(rect.left() + 3.0, rect.top() + 34.0), rect.max - vec2(3.0, 3.0));
        painter.rect_filled(cue_box, crate::theme::round(3.0), Color32::from_rgb(90, 80, 40));
        painter.with_clip_rect(cue_box).text(cue_box.center(), Align2::CENTER_CENTER, &cue, FontId::proportional(11.0), TEXT());
    }

    fn fader(&mut self, ui: &mut Ui, lane: Rect, index: u32) {
        let label = self.bank_label(index);
        let page = self.page;
        let now = ui.input(|i| i.time);
        let button = 44.0;
        let header = Rect::from_min_size(lane.min, vec2(lane.width(), 58.0));
        self.exec_header(ui, header, index);
        let mut y = header.bottom() + 4.0;
        for slot in 0..3 {
            let rect = Rect::from_min_size(pos2(lane.left(), y), vec2(lane.width(), button));
            self.exec_key(ui, rect, index, slot, format!("Fader {label} key {}", slot + 1), false);
            y += button + 4.0;
        }
        let bottom = lane.bottom() - 2.0 * (button + 4.0);
        let track = Rect::from_min_max(pos2(lane.left(), y + 16.0), pos2(lane.right(), bottom - 40.0));
        let response = ui.interact(track, Id::unique(("fader", self.display, self.bank_salt, index)), Sense::click_and_drag());
        response.widget_info(|| egui::WidgetInfo::slider(true, 0.0, format!("Fader {label}")));
        let level = self.fader_level(page, index).unwrap_or(0.0);
        let consumed = response.clicked() && self.exec_function(index);
        let empty = self.executor(page, index).assignment == Assignment::Empty;
        if !consumed
            && !empty
            && (response.dragged() || response.clicked())
            && let Some(pos) = response.interact_pointer_pos()
        {
            let new_level = ((track.bottom() - pos.y) / track.height()).clamp(0.0, 1.0);
            if new_level != level {
                self.exec_fader(page, index, new_level, now);
            }
        }
        let level = self.fader_level(page, index).unwrap_or(0.0);
        let state = self.exec_state(page, index);
        let assignment = self.executor(page, index).assignment;
        let effect = matches!(assignment, Assignment::Effect(_));
        let tint = if assignment == Assignment::Empty { Color32::from_gray(90) } else if effect { GREEN } else { ACCENT };
        let painter = ui.painter();
        let slot = Rect::from_center_size(track.center(), vec2(8.0, track.height()));
        painter.rect_filled(slot, crate::theme::round(4.0), Color32::from_gray(20));
        let filled = Rect::from_min_max(pos2(slot.left(), track.bottom() - level * track.height()), slot.max);
        painter.rect_filled(filled, crate::theme::round(4.0), tint.gamma_multiply(if state.shown() { 0.9 } else { 0.4 }));
        let knob = Rect::from_center_size(pos2(track.center().x, track.bottom() - level * track.height()), vec2(lane.width().min(64.0), 26.0));
        painter.rect(knob, crate::theme::round(4.0), PANEL3(), Stroke::new(1.0, if response.dragged() { tint } else { DIM() }), StrokeKind::Inside);
        painter.text(pos2(lane.center().x, bottom - 8.0), Align2::CENTER_BOTTOM, format!("{:.0}%", level * 100.0), FontId::monospace(12.0), DIM());
        let mut y = bottom;
        for slot in 3..5 {
            let rect = Rect::from_min_size(pos2(lane.left(), y), vec2(lane.width(), button));
            self.exec_key(ui, rect, index, slot, format!("Fader {label} key {}", slot + 1), false);
            y += button + 4.0;
        }
    }

    fn exec_key(&mut self, ui: &mut Ui, rect: Rect, index: u32, slot: usize, accessible: String, button: bool) {
        let page = self.page;
        let now = ui.input(|i| i.time);
        let executor = self.executor(page, index);
        let action = executor.actions[slot];
        let response = ui.interact(rect, Id::unique(("exec-key", self.display, self.bank_salt, index, slot)), Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, accessible.clone()));
        let down = response.is_pointer_button_down_on();
        let key = (index, slot);
        if self.function.is_none() && action.held() {
            if down && !self.pressed_keys.contains(&key) {
                self.pressed_keys.insert(key);
                self.exec_press(page, index, action, now);
            } else if !down && self.pressed_keys.remove(&key) {
                self.exec_release(page, index);
            }
        }
        if response.clicked() {
            if self.long_pressed {
                self.long_pressed = false;
            } else if !self.exec_function(index) && !action.held() {
                self.exec_action(page, index, action, now);
            }
        }
        let state = self.exec_state(page, index);
        let effect = matches!(executor.assignment, crate::playback::Assignment::Effect(_));
        let tint = if effect { GREEN } else { ACCENT };
        let fill = if down {
            tint.gamma_multiply(0.6)
        } else if state.shown() && button {
            tint.gamma_multiply(0.3)
        } else {
            PANEL2()
        };
        let painter = ui.painter();
        painter.rect(rect, crate::theme::round(4.0), fill, Stroke::new(1.0, if down || (button && state.shown()) { tint } else { LINE() }), StrokeKind::Inside);
        if button {
            let label = self.bank_label(index);
            painter.text(rect.left_top() + vec2(5.0, 4.0), Align2::LEFT_TOP, &label, FontId::monospace(10.0), DIM());
            let name = self.exec_name(page, index);
            painter.text(rect.center(), Align2::CENTER_CENTER, &name, FontId::proportional(12.0), if effect { GREEN } else { TEXT() });
            painter.text(rect.center_bottom() - vec2(0.0, 4.0), Align2::CENTER_BOTTOM, action.name(), FontId::monospace(10.0), DIM());
        } else if executor.assignment == Assignment::Empty {
            painter.text(rect.center(), Align2::CENTER_CENTER, "Empty", FontId::proportional(12.0), Color32::from_gray(110));
        } else {
            painter.text(rect.center(), Align2::CENTER_CENTER, action.name(), FontId::monospace(12.0), if action == crate::playback::Action::None { DIM() } else { TEXT() });
        }
    }

    fn exec_button(&mut self, ui: &mut Ui, rect: Rect, index: u32) {
        let page = self.page;
        let now = ui.input(|i| i.time);
        let label = self.bank_label(index);
        let executor = self.executor(page, index);
        let action = executor.actions[0];
        let top = Rect::from_min_max(rect.min, pos2(rect.right(), rect.top() + rect.height() * 0.34));
        let bottom = Rect::from_min_max(pos2(rect.left(), rect.bottom() - rect.height() * 0.22), rect.max);
        let centre = Rect::from_min_max(pos2(rect.left(), top.bottom()), pos2(rect.right(), bottom.top()));
        let go = Rect::from_min_max(pos2(rect.center().x, bottom.top()), bottom.max);
        let whole = ui.interact(rect, Id::unique(("exec-button", self.display, self.bank_salt, index)), Sense::click());
        whole.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Button {label}")));
        let go_response = ui.interact(go, Id::unique(("exec-go", self.display, self.bank_salt, index)), Sense::click());
        go_response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Button {label} action")));
        let down = go_response.is_pointer_button_down_on();
        let key = (index, 0);
        if self.function.is_none() && action.held() {
            if down && !self.pressed_keys.contains(&key) {
                self.pressed_keys.insert(key);
                self.exec_press(page, index, action, now);
            } else if !down && self.pressed_keys.remove(&key) {
                self.exec_release(page, index);
            }
        }
        if go_response.clicked() && !self.exec_function(index) && !action.held() {
            self.exec_action(page, index, action, now);
        }
        if go_response.secondary_clicked() || whole.secondary_clicked() {
            self.open_exec_cues(page, index);
        }
        if whole.clicked() {
            if self.long_pressed {
                self.long_pressed = false;
            } else if !self.exec_function(index)
                && let Some(pos) = whole.interact_pointer_pos()
            {
                if top.contains(pos) {
                    self.open_exec_editor(page, index, None);
                } else if centre.contains(pos) {
                    self.open_exec_cues(page, index);
                }
            }
        }
        let (empty, priority, number, name, cue) = self.exec_summary(index);
        let state = self.exec_state(page, index);
        let painter = ui.painter();
        if empty {
            painter.rect(rect, crate::theme::round(4.0), Color32::from_gray(44), Stroke::new(1.0, LINE()), StrokeKind::Inside);
            painter.text(rect.left_top() + vec2(4.0, 3.0), Align2::LEFT_TOP, index.to_string(), FontId::monospace(10.0), Color32::from_gray(130));
            return;
        }
        let active = state.shown();
        painter.rect(rect, crate::theme::round(4.0), PANEL(), Stroke::new(if active { 2.0 } else { 1.0 }, if active { ACCENT } else { LINE() }), StrokeKind::Inside);
        painter.rect_filled(top.shrink(1.0), crate::theme::round(3.0), if active { ACCENT } else { PANEL3() });
        let ink = if active { INK } else { TEXT() };
        painter.text(top.left_top() + vec2(4.0, 2.0), Align2::LEFT_TOP, index.to_string(), FontId::monospace(10.0), ink);
        painter.text(top.center_top() + vec2(0.0, 2.0), Align2::CENTER_TOP, &priority, FontId::monospace(10.0), ink);
        painter.text(top.right_top() + vec2(-4.0, 2.0), Align2::RIGHT_TOP, &number, FontId::monospace(10.0), ink);
        painter.with_clip_rect(top).text(top.center_bottom() - vec2(0.0, 3.0), Align2::CENTER_BOTTOM, &name, FontId::proportional(12.0), ink);
        let painter = painter.with_clip_rect(centre);
        let mut parts = cue.splitn(2, ' ');
        let (cue_number, cue_name) = (parts.next().unwrap_or_default().to_string(), parts.next().unwrap_or_default().to_string());
        painter.text(centre.center() - vec2(4.0, 0.0), Align2::RIGHT_CENTER, &cue_number, FontId::proportional(13.0), Color32::from_rgb(90, 160, 255));
        painter.text(centre.center(), Align2::LEFT_CENTER, &cue_name, FontId::proportional(12.0), TEXT());
        let painter = ui.painter();
        painter.line_segment([bottom.left_top(), bottom.right_top()], Stroke::new(1.0, LINE()));
        let meter = Rect::from_min_max(bottom.min + vec2(4.0, bottom.height() * 0.35), pos2(go.left() - 4.0, bottom.bottom() - bottom.height() * 0.35));
        painter.rect_filled(meter, crate::theme::round(2.0), Color32::from_gray(20));
        let level = if active { self.fader_level(page, index).unwrap_or(1.0) } else { 0.0 };
        painter.rect_filled(Rect::from_min_size(meter.min, vec2(meter.width() * level, meter.height())), crate::theme::round(2.0), ACCENT);
        painter.rect_filled(go.shrink(1.0), crate::theme::round(2.0), if down { ACCENT.gamma_multiply(0.6) } else { PANEL2() });
        painter.text(go.center(), Align2::CENTER_CENTER, action.name(), FontId::proportional(11.0), if active { ACCENT } else { TEXT() });
    }

    fn button_groups(&mut self, ui: &mut Ui, area: Rect, first: u32, groups: u8, per_group: u8) {
        let groups = groups as usize;
        let per_row = match groups {
            0..=3 => groups.max(1),
            4 => 2,
            5..=6 => 3,
            7..=8 => 4,
            _ => 4,
        };
        let rows = groups.div_ceil(per_row);
        let size = vec2((area.width() - GAP * (per_row as f32 + 1.0)) / per_row as f32, (area.height() - GAP * (rows as f32 + 1.0)) / rows as f32);
        let (columns, lines) = match per_group {
            4 => (2, 2),
            8 => (4, 2),
            16 => (4, 4),
            _ => (8, 4),
        };
        for g in 0..groups {
            let frame = Rect::from_min_size(area.min + vec2(GAP + (g % per_row) as f32 * (size.x + GAP), GAP + (g / per_row) as f32 * (size.y + GAP)), size);
            ui.painter().rect(frame, crate::theme::round(6.0), PANEL(), Stroke::new(1.0, LINE()), StrokeKind::Inside);
            let inner = frame.shrink(6.0);
            let cell = vec2(inner.width() / columns as f32, inner.height() / lines as f32);
            for b in 0..per_group as usize {
                let index = first + (g * per_group as usize + b) as u32;
                let rect = Rect::from_min_size(inner.min + vec2((b % columns) as f32 * cell.x, (b / columns) as f32 * cell.y), cell).shrink(3.0);
                self.exec_button(ui, rect, index);
            }
        }
    }

    pub(super) fn bank_editor(&mut self, ctx: &egui::Context) {
        let Some(screen) = self.bank_editor else { return };
        let Some(mut bank) = self.fader_screens.get(screen).copied() else {
            self.bank_editor = None;
            return;
        };
        let mut close = false;
        let modal = egui::Modal::new(Id::unique("bank-editor")).show(ctx, |ui| super::steady(ui, "bank-editor", |ui| {
            ui.set_width(420.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("Fader screen {}", screen + 1)).size(18.0).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let response = ui.add(egui::Button::new(RichText::new("X").size(18.0).strong().color(crate::theme::TEXT())).fill(crate::theme::RED).min_size(vec2(48.0, 44.0)));
                    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Close"));
                    close = response.clicked();
                });
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                for (kind, name) in [(FaderScreen::faders(), "Faders"), (FaderScreen::buttons(), "Buttons")] {
                    let selected = std::mem::discriminant(&bank) == std::mem::discriminant(&kind);
                    if ui.add(egui::Button::selectable(selected, RichText::new(name).size(15.0)).min_size(vec2(140.0, 48.0))).clicked() && !selected {
                        bank = kind;
                    }
                }
            });
            ui.add_space(6.0);
            let combo = |ui: &mut Ui, label: &str, value: &mut u8, options: &[u8]| {
                let choices: Vec<String> = options.iter().map(|o| o.to_string()).collect();
                if let Some(i) = super::hold_combo(ui, label, &choices, options.iter().position(|o| o == value), 120.0) {
                    *value = options[i];
                }
            };
            match &mut bank {
                FaderScreen::Faders { count } => combo(ui, "Faders", count, &FaderScreen::FADER_COUNTS),
                FaderScreen::Buttons { groups, per_group } => {
                    combo(ui, "Groups", groups, &FaderScreen::GROUP_COUNTS);
                    combo(ui, "Buttons per group", per_group, &FaderScreen::BUTTON_COUNTS);
                }
            }
            ui.add_space(8.0);
            if big_button(ui, "Done", vec2(140.0, 48.0)).clicked() {
                close = true;
            }
        }));
        self.fader_screens[screen] = bank;
        if close || modal.should_close() {
            self.bank_editor = None;
        }
    }
}

/// A Faders or Buttons window keeps its scale as a percent in `columns`; 0 is 100%.
pub(super) fn playback_scale(columns: u16) -> f32 {
    if columns == 0 { 1.0 } else { (columns as f32 / 100.0).clamp(0.3, 3.0) }
}
