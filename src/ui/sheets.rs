use egui::{Align, Align2, Color32, FontId, Layout, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use egui_extras::{Column, TableBuilder};

use super::{Console, Target};
use crate::effects::Channel;
use crate::screens::View;
use crate::show::{Attribute, DRAFT, Value};
use crate::theme::{ACCENT, DIM, GREEN, LINE, PANEL, PANEL2, PANEL3, TEXT};

pub(super) const SHEET_DMX: u16 = 1;
pub(super) const SHEET_PATCH: u16 = 2;
pub(super) fn dmx_columns(columns: u16) -> usize {
    if columns == 0 { 20 } else { columns as usize }
}
const PROGRAMMER: Color32 = Color32::from_rgb(255, 72, 72);
const HEADER: f32 = 22.0;
const ROW: f32 = 28.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum FixtureColumn {
    Id,
    Patch,
    Name,
    Type,
    Channel(Channel),
    Axis(usize),
}

impl FixtureColumn {
    fn title(self) -> String {
        match self {
            FixtureColumn::Id => "ID".into(),
            FixtureColumn::Patch => "PATCH".into(),
            FixtureColumn::Name => "NAME".into(),
            FixtureColumn::Type => "TYPE".into(),
            FixtureColumn::Channel(channel) => channel.name().to_uppercase(),
            FixtureColumn::Axis(axis) => ["X", "Y", "Z"][axis].into(),
        }
    }

    fn width(self) -> f32 {
        match self {
            FixtureColumn::Id => 56.0,
            FixtureColumn::Patch => 72.0,
            FixtureColumn::Name => 120.0,
            FixtureColumn::Type => 110.0,
            FixtureColumn::Channel(channel) => (channel.name().len() as f32 * 6.5 + 16.0).max(64.0),
            FixtureColumn::Axis(_) => 64.0,
        }
    }

    pub(super) fn editable(self) -> bool {
        matches!(self, FixtureColumn::Channel(_) | FixtureColumn::Axis(_))
    }
}

#[derive(Clone, Debug)]
pub(super) struct SheetBackup {
    cell: (usize, usize),
    fixture: crate::show::Fixture,
    programmer: Option<crate::show::Touched>,
    applied: Option<std::collections::BTreeMap<Channel, (Attribute, u16)>>,
}

struct GridLook<'a> {
    cursor: Option<(usize, usize)>,
    reveal: bool,
    starts_range: &'a [bool],
    labels: &'a [usize],
}

#[derive(Default)]
struct GridEvents {
    clicked: Option<(usize, usize)>,
    range: Option<(usize, usize)>,
}

#[allow(clippy::too_many_arguments)]
fn grid(
    ui: &mut Ui,
    salt: egui::Id,
    heads: &[(String, f32)],
    rows: usize,
    look: GridLook<'_>,
    anchor: &mut Option<usize>,
    selected: &dyn Fn(usize) -> bool,
    cell: &mut dyn FnMut(usize, usize) -> (String, Color32),
) -> GridEvents {
    let mut events = GridEvents::default();
    let lefts: Vec<f32> = heads.iter().scan(0.0, |x, (_, w)| {
        let left = *x;
        *x += w;
        Some(left)
    }).collect();
    let width: f32 = heads.iter().map(|(_, w)| w).sum();
    ui.style_mut().spacing.scroll = egui::style::ScrollStyle::thin();
    ui.style_mut().spacing.scroll.bar_width = 6.0;
    egui::ScrollArea::both().id_salt(salt).auto_shrink([false, false]).scroll_source(egui::scroll_area::ScrollSource::SCROLL_BAR | egui::scroll_area::ScrollSource::MOUSE_WHEEL).show_viewport(ui, |ui, viewport| {
        let size = vec2(width.max(viewport.width()), HEADER + rows as f32 * ROW);
        let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Grid, true, "Sheet grid"));
        let visible = viewport.translate(rect.min.to_vec2());
        let painter = ui.painter_at(visible);
        let cell_rect = |row: usize, col: usize| Rect::from_min_size(pos2(rect.left() + lefts[col], rect.top() + HEADER + row as f32 * ROW), vec2(heads[col].1, ROW));
        let first = ((viewport.top() - HEADER) / ROW).floor().max(0.0) as usize;
        let last = (((viewport.bottom() - HEADER) / ROW).ceil().max(0.0) as usize + 1).min(rows);
        let font = FontId::monospace(if heads.iter().any(|(_, w)| *w < 40.0) { 11.0 } else { 13.0 });
        for row in first..last {
            let line = Rect::from_min_size(pos2(rect.left(), rect.top() + HEADER + row as f32 * ROW), vec2(width, ROW));
            let fill = if selected(row) { ACCENT.gamma_multiply(0.22) } else if row % 2 == 1 { PANEL2() } else { PANEL() };
            painter.rect_filled(line, crate::theme::round(0.0), fill);
            for col in 0..heads.len() {
                let area = cell_rect(row, col);
                if !area.intersects(visible) {
                    continue;
                }
                painter.rect_stroke(area, crate::theme::round(0.0), Stroke::new(1.0, LINE()), StrokeKind::Inside);
                let (text, colour) = cell(row, col);
                if look.labels.contains(&col) && !text.is_empty() {
                    let hover = ui.interact(area, salt.with((row, col)), Sense::hover());
                    let label = text.clone();
                    hover.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Label, true, label.clone()));
                }
                painter.with_clip_rect(area.shrink(2.0).intersect(visible)).text(pos2(area.left() + 6.0, area.center().y), Align2::LEFT_CENTER, text, font.clone(), colour);
            }
        }
        if let Some((row, col)) = look.cursor.filter(|(r, c)| *r < rows && *c < heads.len()) {
            let area = cell_rect(row, col);
            painter.rect_stroke(area, crate::theme::round(2.0), Stroke::new(2.0, ACCENT), StrokeKind::Inside);
            if look.reveal {
                ui.scroll_to_rect(Rect::from_min_max(area.min - vec2(0.0, HEADER), area.max), None);
            }
        }
        let head = Rect::from_min_size(pos2(rect.left(), visible.top()), vec2(width, HEADER));
        painter.rect_filled(head, crate::theme::round(0.0), PANEL3());
        for (col, (title, w)) in heads.iter().enumerate() {
            let area = Rect::from_min_size(pos2(rect.left() + lefts[col], head.top()), vec2(*w, HEADER));
            painter.with_clip_rect(area.shrink(1.0).intersect(visible)).text(pos2(area.left() + 6.0, area.center().y), Align2::LEFT_CENTER, title, FontId::monospace(10.0), DIM());
        }
        let hit = |pos: Pos2, clamp: bool| -> Option<(usize, usize)> {
            if rows == 0 || (!clamp && (pos.y < visible.top() + HEADER || !visible.contains(pos))) {
                return None;
            }
            let y = if clamp { pos.y.clamp(visible.top() + HEADER, visible.bottom() - 1.0) } else { pos.y };
            let row = ((y - rect.top() - HEADER) / ROW).floor().max(0.0) as usize;
            let x = pos.x - rect.left();
            let col = lefts.iter().rposition(|l| *l <= x).unwrap_or(0);
            (row < rows || clamp).then_some((row.min(rows - 1), col))
        };
        if response.clicked() {
            events.clicked = response.interact_pointer_pos().and_then(|p| hit(p, false)).filter(|(_, c)| x_inside(*c, heads.len()));
        }
        if response.drag_started() {
            *anchor = ui.input(|i| i.pointer.press_origin()).and_then(|p| hit(p, false)).filter(|(_, c)| look.starts_range.get(*c).copied().unwrap_or(false)).map(|(r, _)| r);
        }
        if response.dragged() {
            match *anchor {
                Some(from) => {
                    if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
                        if pos.y > visible.bottom() - 24.0 {
                            ui.scroll_with_delta(vec2(0.0, -ROW * 0.5));
                            ui.ctx().request_repaint();
                        } else if pos.y < visible.top() + HEADER + 8.0 {
                            ui.scroll_with_delta(vec2(0.0, ROW * 0.5));
                            ui.ctx().request_repaint();
                        }
                        if let Some((row, _)) = hit(pos, true) {
                            events.range = Some((from, row));
                        }
                    }
                }
                None => ui.scroll_with_delta(response.drag_delta()),
            }
        }
        if !ui.input(|i| i.pointer.any_down()) {
            *anchor = None;
        }
    });
    events
}

fn x_inside(col: usize, count: usize) -> bool {
    col < count
}

fn view_cells(console: &Console, view: View, option: u16, columns: usize) -> (usize, usize) {
    match view {
        View::Fixtures => (console.show.fixtures.len(), console.fixture_columns(option).len()),
        _ => ((crate::show::UNIVERSE_SIZE as usize).div_ceil(columns), columns + 1),
    }
}

fn heading(ui: &mut Ui, title: &str) {
    ui.label(RichText::new(title).monospace().size(10.0).color(DIM()));
}

fn percent(value: f32) -> String {
    crate::show::value_text(value)
}

impl Console {
    pub(super) fn sheet_options(&self, view: View) -> Vec<String> {
        match view {
            View::PresetSheet => Attribute::ALL.iter().map(|a| a.name().to_string()).collect(),
            View::EffectSheet => vec!["All".into(), "Running".into()],
            View::CueSheet if self.show.sequences.is_empty() => vec!["No sequence".into()],
            View::CueSheet => self.show.sequences.values().map(|s| s.name.clone()).collect(),
            View::SequenceSheet => vec!["All".into()],
            View::Clock => super::clock::CLOCK_FORMATS.iter().map(|f| f.to_string()).collect(),
            View::DmxSheet => {
                let mut options = vec!["All patched universes".to_string()];
                options.extend(self.show.universes().iter().map(|u| format!("Universe {u}")));
                options
            }
            _ => Vec::new(),
        }
    }

    pub(super) fn sheet(&mut self, ui: &mut Ui, panel: usize, view: View, option: u16) {
        if view == View::Fixtures {
            ui.horizontal(|ui| self.fixture_sheet_bar(ui, panel, option));
            ui.add_space(4.0);
            ui.push_id(("sheet", panel), |ui| self.fixtures(ui, panel, option));
            return;
        }
        let options = self.sheet_options(view);
        let option = (option as usize).min(options.len().saturating_sub(1));
        if view == View::DmxSheet {
            // The universe is chosen in the window options.
            ui.push_id(("sheet", panel), |ui| self.dmx_sheet(ui, panel, option));
            return;
        }
        ui.horizontal(|ui| {
            let text = RichText::new(format!("{}     ", options[option])).size(14.0).color(TEXT());
            let response = ui.add(egui::Button::new(text).fill(PANEL3()).min_size(vec2(130.0, 34.0)));
            super::dropdown_arrow(ui.painter(), response.rect, DIM());
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{} option", view.name())));
            if self.long_press(ui, &response, Target::Sheet(panel)) || response.secondary_clicked() {
                self.menu = Some(super::Menu { target: Target::Sheet(panel), anchor: response.rect });
            }
            if response.clicked() {
                if self.long_pressed {
                    self.long_pressed = false;
                } else if let Some(p) = self.screens[self.current].panels.get_mut(panel) {
                    p.option = ((option + 1) % options.len()) as u16;
                }
            }
            ui.label(RichText::new("tap: next · hold: choose").size(11.0).color(DIM()));
        });
        ui.add_space(4.0);
        ui.push_id(("sheet", panel), |ui| match view {
            View::PresetSheet => self.preset_sheet(ui, Attribute::ALL[option]),
            View::EffectSheet => self.effect_sheet(ui, option == 1),
            View::CueSheet => match self.show.sequences.values().nth(option) {
                Some(sequence) => cue_sheet(ui, sequence),
                None => empty_sheet(ui, &["CUE", "NAME", "RUN", "FADE", "DELAY"], "No cues yet"),
            },
            View::SequenceSheet => self.sequence_sheet(ui),
            View::DmxSheet => self.dmx_sheet(ui, panel, option),
            _ => {}
        });
    }

    pub(super) fn sheet_choice(&mut self, panel: usize, choice: &str) {
        let Some(view) = self.screens[self.current].panels.get(panel).map(|p| p.view) else { return };
        if let Some(index) = self.sheet_options(view).iter().position(|o| o == choice) {
            self.screens[self.current].panels[panel].option = index as u16;
        }
    }

    pub(super) fn fixture_columns(&self, option: u16) -> Vec<FixtureColumn> {
        let mut channels: Vec<Channel> = self.show.fixtures.iter().flat_map(|f| f.channel_list()).collect();
        channels.sort();
        channels.dedup();
        let mut columns = vec![FixtureColumn::Id];
        if option & SHEET_PATCH != 0 {
            columns.push(FixtureColumn::Patch);
        }
        columns.extend([FixtureColumn::Name, FixtureColumn::Type]);
        columns.extend(channels.into_iter().map(FixtureColumn::Channel));
        columns.extend((0..3).map(FixtureColumn::Axis));
        columns
    }

    fn fixture_cell(&self, row: usize, column: FixtureColumn, option: u16) -> String {
        let Some(fixture) = self.show.fixtures.get(row) else { return String::new() };
        match column {
            FixtureColumn::Id => fixture.label(),
            FixtureColumn::Patch => fixture.patch.map(|p| p.label()).unwrap_or_default(),
            FixtureColumn::Name => fixture.name.clone(),
            FixtureColumn::Type => fixture.type_label(),
            FixtureColumn::Channel(channel) if fixture.has(channel) => {
                let value = fixture.channel(channel);
                if option & SHEET_DMX != 0 { format!("{:.0}", value * 255.0) } else { crate::show::value_text(value) }
            }
            FixtureColumn::Channel(_) => String::new(),
            FixtureColumn::Axis(axis) => format!("{:.2}", fixture.place.offset[axis]),
        }
    }

    fn fixtures(&mut self, ui: &mut Ui, panel: usize, option: u16) {
        let mut effected: std::collections::BTreeMap<u32, Vec<Channel>> = std::collections::BTreeMap::new();
        for effect in self.show.effects.iter().filter(|e| e.running()) {
            let Some(run) = &effect.run else { continue };
            for layer in &effect.layers {
                let channels: &[Channel] = match layer.target {
                    crate::effects::Target::Channel(channel) => &[channel],
                    crate::effects::Target::Position => &[Channel::Pan, Channel::Tilt],
                    crate::effects::Target::ColourMix => &[Channel::Red, Channel::Green, Channel::Blue],
                };
                let fixtures = if effect.scope_of(layer) == crate::effects::Scope::Selective { effect.fixtures_of(layer) } else { &run.fixtures };
                for id in fixtures {
                    effected.entry(*id).or_default().extend_from_slice(channels);
                }
            }
        }
        let columns = self.fixture_columns(option);
        let heads: Vec<(String, f32)> = columns.iter().map(|c| (c.title(), c.width())).collect();
        let starts_range: Vec<bool> = columns.iter().map(|c| !c.editable()).collect();
        let linked = self.sheet_linked(panel);
        let cursor = linked.then_some(self.sheet_cursor);
        let reveal = std::mem::take(&mut self.sheet_reveal) && linked;
        let mut anchor = self.sheet_anchor.take();
        let show = &self.show;
        let events = grid(
            ui,
            egui::Id::unique(("fixture-grid", panel)),
            &heads,
            show.fixtures.len(),
            GridLook { cursor, reveal, starts_range: &starts_range, labels: &[0, columns.iter().position(|c| *c == FixtureColumn::Name).unwrap_or(1)] },
            &mut anchor,
            &|row| show.fixtures.get(row).is_some_and(|f| show.is_selected(f.id)),
            &mut |row, col| {
                let column = columns[col];
                let text = self.fixture_cell(row, column, option);
                let fixture = &show.fixtures[row];
                let colour = match column {
                    FixtureColumn::Id if fixture.typed.as_ref().is_some_and(|t| t.parent.is_some()) => DIM(),
                    FixtureColumn::Id | FixtureColumn::Name => TEXT(),
                    FixtureColumn::Channel(channel) if show.mark(fixture.id, channel).stored() => PROGRAMMER,
                    FixtureColumn::Channel(channel) if effected.get(&fixture.id).is_some_and(|list| list.contains(&channel)) => crate::theme::PINK,
                    FixtureColumn::Channel(_) | FixtureColumn::Axis(_) => TEXT(),
                    _ => DIM(),
                };
                (text, colour)
            },
        );
        self.sheet_anchor = anchor;
        if let Some((row, col)) = events.clicked {
            if linked {
                self.sheet_move_to((row, col));
            } else if let Some(id) = self.show.fixtures.get(row).map(|f| f.id) {
                self.sheet_cursor = (row, col);
                self.tap_fixture(id, ui.input(|i| i.modifiers.command));
            }
        }
        if let Some((from, to)) = events.range {
            let (from, to) = (from.min(to), from.max(to));
            let ids: Vec<u32> = self.show.fixtures[from..=to.min(self.show.fixtures.len() - 1)].iter().map(|f| f.id).collect();
            self.show.select(&ids);
        }
    }

    fn preset_sheet(&self, ui: &mut Ui, attribute: Attribute) {
        let presets: Vec<_> = self.show.pool(attribute).presets.iter().collect();
        if presets.is_empty() {
            ui.label(RichText::new(format!("No {} presets stored", attribute.name())).color(DIM()));
            return;
        }
        TableBuilder::new(ui)
            .striped(true)
            .cell_layout(Layout::left_to_right(Align::Center))
            .column(Column::exact(60.0))
            .column(Column::initial(140.0).at_least(90.0))
            .column(Column::initial(70.0))
            .column(Column::initial(130.0))
            .column(Column::remainder().at_least(90.0))
            .header(20.0, |mut header| {
                for title in ["PRESET", "NAME", "DIM", "POSITION", "COLOUR"] {
                    header.col(|ui| heading(ui, title));
                }
            })
            .body(|body| {
                body.rows(30.0, presets.len(), |mut row| {
                    let (number, preset) = presets[row.index()];
                    let (dimmer, position, colour) = match &preset.value {
                        Value::All { dimmer, pan, tilt, colour } => (Some(*dimmer), Some((*pan, *tilt)), Some(colour)),
                        Value::Dimmer(level) => (Some(*level), None, None),
                        Value::Position { pan, tilt } => (None, Some((*pan, *tilt)), None),
                        Value::Colour(colour) => (None, None, Some(colour)),
                        Value::Empty => (None, None, None),
                    };
                    row.col(|ui| {
                        ui.label(RichText::new(format!("{}.{number}", attribute.index())).monospace());
                    });
                    row.col(|ui| {
                        ui.label(&preset.name);
                    });
                    row.col(|ui| {
                        ui.label(RichText::new(dimmer.map_or("—".into(), percent)).monospace().color(DIM()));
                    });
                    row.col(|ui| {
                        let text = position.map_or("—".into(), |(pan, tilt)| format!("P {} T {}", percent(pan), percent(tilt)));
                        ui.label(RichText::new(text).monospace().color(DIM()));
                    });
                    row.col(|ui| match colour {
                        Some(colour) => {
                            let (rect, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
                            ui.painter().rect_filled(rect, crate::theme::round(2.0), colour.rgb);
                            ui.label(&colour.name);
                        }
                        None => {
                            ui.label(RichText::new("—").color(DIM()));
                        }
                    });
                });
            });
    }

    fn effect_sheet(&self, ui: &mut Ui, running_only: bool) {
        let effects: Vec<_> = self.show.effects.iter().filter(|e| e.id != DRAFT && (!running_only || e.running())).collect();
        if effects.is_empty() {
            ui.label(RichText::new(if running_only { "No effects running" } else { "No effects stored" }).color(DIM()));
            return;
        }
        TableBuilder::new(ui)
            .striped(true)
            .cell_layout(Layout::left_to_right(Align::Center))
            .column(Column::exact(50.0))
            .column(Column::initial(120.0).at_least(80.0))
            .columns(Column::initial(84.0).at_least(60.0), 8)
            .column(Column::remainder().at_least(70.0))
            .header(20.0, |mut header| {
                for title in ["EFFECT", "NAME", "ATTRIBUTE", "SELECTION", "FORM", "SPEED", "PHASE", "WIDTH", "HIGH/LOW", "FIXTURES", "STATE"] {
                    header.col(|ui| heading(ui, title));
                }
            })
            .body(|body| {
                body.rows(30.0, effects.len(), |mut row| {
                    let effect = effects[row.index()];
                    let cells = [
                        effect.id.to_string(),
                        effect.name.clone(),
                        effect.layers.iter().map(|l| l.target.name()).collect::<Vec<_>>().join(", "),
                        effect.scope.name().into(),
                        effect.layers.first().map(|l| if l.target == crate::effects::Target::Position { l.path.name(&self.show.forms) } else { l.form.name(&self.show.forms) }).unwrap_or_default(),
                        effect.layers.first().map(|l| l.speed.label(" BPM")).unwrap_or_default(),
                        effect.layers.first().map(|l| l.phase.label("°")).unwrap_or_default(),
                        effect.layers.first().map(|l| l.width.label("%")).unwrap_or_default(),
                        effect.layers.first().map(|l| format!("{} / {}", l.high.label(""), l.low.label(""))).unwrap_or_default(),
                        self.show.effect_targets(effect.id).len().to_string(),
                    ];
                    for (i, text) in cells.into_iter().enumerate() {
                        row.col(|ui| {
                            let colour = if i == 1 { TEXT() } else { DIM() };
                            ui.label(RichText::new(text).monospace().color(colour));
                        });
                    }
                    row.col(|ui| {
                        let (text, colour) = if effect.running() { ("Running", GREEN) } else { ("Off", DIM()) };
                        ui.label(RichText::new(text).monospace().color(colour));
                    });
                });
            });
    }
}

fn cue_sheet(ui: &mut Ui, sequence: &crate::playback::Sequence) {
    TableBuilder::new(ui)
        .striped(true)
        .cell_layout(Layout::left_to_right(Align::Center))
        .column(Column::exact(60.0))
        .column(Column::initial(140.0).at_least(90.0))
        .columns(Column::initial(80.0), 4)
        .column(Column::remainder().at_least(80.0))
        .header(20.0, |mut header| {
            for title in ["CUE", "NAME", "RUN", "TIME", "FADE", "DELAY", "FIXTURES"] {
                header.col(|ui| heading(ui, title));
            }
        })
        .body(|body| {
            body.rows(30.0, sequence.cues.len(), |mut row| {
                let cue = &sequence.cues[row.index()];
                let time = if cue.trigger == crate::playback::Trigger::Time { format!("{}s", cue.time) } else { "—".into() };
                let cells = [cue.number.to_string(), cue.name.clone(), cue.trigger.name().into(), time, format!("{}s", cue.fade), format!("{}s", cue.delay), cue.values.len().to_string()];
                for (i, text) in cells.into_iter().enumerate() {
                    row.col(|ui| {
                        ui.label(RichText::new(text).monospace().color(if i == 1 { TEXT() } else { DIM() }));
                    });
                }
            });
        });
}

impl Console {
    /// The universes a DMX sheet shows: every patched one (option 0) or just one.
    fn dmx_universes(&self, option: usize) -> Vec<u16> {
        let universes = self.show.universes();
        let shown = if option == 0 { universes } else { universes.get(option - 1).map(|u| vec![*u]).unwrap_or_default() };
        if shown.is_empty() { vec![1] } else { shown }
    }

    /// The values of the shown universes, one after the other.
    pub(super) fn dmx_values(&self, option: usize) -> Vec<(u16, Vec<u8>)> {
        let looks = self.live(self.now);
        let mut dmx = self.show.dmx(&looks);
        self.dmx_universes(option).into_iter().map(|u| (u, dmx.remove(&u).unwrap_or_else(|| vec![0; crate::show::UNIVERSE_SIZE as usize]))).collect()
    }

    fn dmx_value(&self, option: u16, columns: usize, cell: (usize, usize)) -> Option<u8> {
        let (universe, address) = self.dmx_cell(option, columns, cell)?;
        let values = self.dmx_values(option as usize);
        values.iter().find(|(u, _)| *u == universe)?.1.get(address as usize - 1).copied()
    }

    fn dmx_sheet(&mut self, ui: &mut Ui, panel: usize, option: usize) {
        let values = self.dmx_values(option);
        let columns = dmx_columns(self.screens[self.current].panels.get(panel).map_or(0, |p| p.columns));
        let width = ((ui.available_width() - 70.0 - 10.0) / columns as f32).floor().max(26.0);
        let mut heads = vec![("ADDR".to_string(), 70.0)];
        heads.extend((1..=columns).map(|c| (c.to_string(), width)));
        let starts_range = vec![false; heads.len()];
        let rows_per = (crate::show::UNIVERSE_SIZE as usize).div_ceil(columns);
        let linked = self.sheet_linked(panel);
        let cursor = linked.then_some(self.sheet_cursor);
        let reveal = std::mem::take(&mut self.sheet_reveal) && linked;
        let mut anchor = None;
        let events = grid(
            ui,
            egui::Id::unique(("dmx-grid", panel)),
            &heads,
            values.len() * rows_per,
            GridLook { cursor, reveal, starts_range: &starts_range, labels: &[0] },
            &mut anchor,
            &|_| false,
            &mut |row, col| {
                let (universe, row) = (values[row / rows_per].0, row % rows_per);
                if col == 0 {
                    return (format!("{universe}.{:03}", row * columns + 1), if row == 0 { TEXT() } else { DIM() });
                }
                if row * columns + col > crate::show::UNIVERSE_SIZE as usize {
                    return (String::new(), DIM());
                }
                match values.iter().find(|(u, _)| *u == universe).and_then(|(_, v)| v.get(row * columns + col - 1)) {
                    Some(value) => (value.to_string(), if *value > 0 { GREEN } else { DIM().gamma_multiply(0.6) }),
                    None => (String::new(), DIM()),
                }
            },
        );
        if let Some(cell) = events.clicked {
            if linked {
                self.sheet_move_to(cell);
            } else {
                self.sheet_cursor = cell;
            }
        }
    }

    fn sequence_sheet(&self, ui: &mut Ui) {
        let sequences: Vec<_> = self.show.sequences.values().collect();
        if sequences.is_empty() {
            ui.label(RichText::new("No sequences yet. Store the programmer on an executor to make one.").color(DIM()));
            return;
        }
        TableBuilder::new(ui)
            .striped(true)
            .cell_layout(Layout::left_to_right(Align::Center))
            .column(Column::exact(80.0))
            .column(Column::initial(160.0).at_least(90.0))
            .column(Column::initial(70.0))
            .column(Column::initial(160.0))
            .column(Column::remainder().at_least(90.0))
            .header(20.0, |mut header| {
                for title in ["SEQUENCE", "NAME", "CUES", "EXECUTORS", "STATE"] {
                    header.col(|ui| heading(ui, title));
                }
            })
            .body(|body| {
                body.rows(30.0, sequences.len(), |mut row| {
                    let sequence = sequences[row.index()];
                    let mut execs = Vec::new();
                    let mut running = None;
                    for (page, p) in &self.pages {
                        for (index, executor) in &p.executors {
                            if executor.assignment == crate::playback::Assignment::Sequence(sequence.id) {
                                execs.push(format!("{page}.{index}"));
                                let state = self.exec_state(*page, *index);
                                if state.shown() {
                                    running = sequence.cues.get(state.cue).map(|c| c.number);
                                }
                            }
                        }
                    }
                    let state = running.map_or("Off".to_string(), |cue| format!("Cue {cue}"));
                    let cells = [sequence.id.to_string(), sequence.name.clone(), sequence.cues.len().to_string(), execs.join(", "), state];
                    for (i, text) in cells.into_iter().enumerate() {
                        row.col(|ui| {
                            let colour = if i == 4 && running.is_some() { GREEN } else if i == 1 { TEXT() } else { DIM() };
                            ui.label(RichText::new(text).monospace().color(colour));
                        });
                    }
                });
            });
    }
}

fn empty_sheet(ui: &mut Ui, columns: &[&str], note: &str) {
    ui.horizontal(|ui| {
        for title in columns {
            ui.add_sized(vec2(110.0, 18.0), egui::Label::new(RichText::new(*title).monospace().size(10.0).color(DIM())));
        }
    });
    ui.separator();
    ui.label(RichText::new(note).color(DIM()));
}

impl Console {
    fn fixture_sheet_bar(&mut self, ui: &mut Ui, panel: usize, option: u16) {
        if ui.add(egui::Button::selectable(option & SHEET_PATCH != 0, RichText::new("Show Patch Address").size(14.0)).min_size(vec2(150.0, 34.0))).clicked()
            && let Some(p) = self.screens[self.current].panels.get_mut(panel)
        {
            p.option = option ^ SHEET_PATCH;
        }
    }

    pub(super) fn toggle_sheet_link(&mut self, panel: usize) {
        let on = self.sheet_linked(panel);
        self.sheet_release();
        if on {
            self.sheet_link = None;
            self.message = Ok("Encoders back to the attributes".into());
        } else {
            self.sheet_link = self.screens[self.current].panels.get(panel).map(|p| (self.current, panel, p.view));
            self.wheels_open = true;
            self.sheet_reveal = true;
            self.message = Ok("Encoder 1 changes the cell, 2 moves across, 3 moves down, 4 Hold or Release".into());
        }
    }

    pub(super) fn sheet_link_view(&self) -> Option<(View, u16, usize)> {
        let (screen, panel, view) = self.sheet_link?;
        if screen != self.current {
            return None;
        }
        let p = self.screens.get(screen)?.panels.get(panel)?;
        (p.view == view && matches!(view, View::Fixtures | View::DmxSheet)).then_some((p.view, p.option, dmx_columns(p.columns)))
    }

    pub(super) fn sheet_linked(&self, panel: usize) -> bool {
        self.sheet_link.is_some_and(|(screen, at, _)| screen == self.current && at == panel) && self.sheet_link_view().is_some()
    }

    pub(super) fn sheet_move_to(&mut self, cell: (usize, usize)) {
        let Some((view, option, columns)) = self.sheet_link_view() else { return };
        let (rows, cols) = view_cells(self, view, option, columns);
        let cell = (cell.0.min(rows.saturating_sub(1)), cell.1.min(cols.saturating_sub(1)));
        if cell != self.sheet_cursor {
            self.sheet_release();
            self.sheet_cursor = cell;
            self.sheet_reveal = true;
        }
    }

    pub(super) fn sheet_release(&mut self) {
        let Some(backup) = self.sheet_backup.take() else { return };
        if self.sheet_hold {
            return;
        }
        let id = backup.fixture.id;
        if let Some(fixture) = self.show.fixtures.iter_mut().find(|f| f.id == id) {
            *fixture = backup.fixture;
        }
        match backup.programmer {
            Some(touched) => {
                self.show.programmer.insert(id, touched);
            }
            None => {
                self.show.programmer.remove(&id);
            }
        }
        match backup.applied {
            Some(applied) => {
                self.show.applied.insert(id, applied);
            }
            None => {
                self.show.applied.remove(&id);
            }
        }
    }

    fn sheet_backup_for(&mut self, id: u32) {
        let cell = self.sheet_cursor;
        if self.sheet_backup.as_ref().is_some_and(|b| b.cell == cell) {
            return;
        }
        self.sheet_release();
        let Some(fixture) = self.show.fixture(id).cloned() else { return };
        self.checkpoint();
        self.sheet_backup = Some(SheetBackup { cell, fixture, programmer: self.show.programmer.get(&id).cloned(), applied: self.show.applied.get(&id).cloned() });
    }

    fn dmx_cell(&self, option: u16, columns: usize, cell: (usize, usize)) -> Option<(u16, u16)> {
        let rows_per = (crate::show::UNIVERSE_SIZE as usize).div_ceil(columns);
        let universe = *self.dmx_universes(option as usize).get(cell.0 / rows_per)?;
        let address = (cell.0 % rows_per) * columns + cell.1;
        (cell.1 > 0 && address <= crate::show::UNIVERSE_SIZE as usize).then_some((universe, address as u16))
    }

    pub(super) fn sheet_text(&self, slot: usize) -> (String, String) {
        let Some((view, option, columns)) = self.sheet_link_view() else { return Default::default() };
        let (row, col) = self.sheet_cursor;
        match (slot, view) {
            (0, View::Fixtures) => {
                let column = self.fixture_columns(option).get(col).copied();
                let text = column.map(|c| self.fixture_cell(row, c, option)).unwrap_or_default();
                let lock = if column.is_some_and(|c| c.editable()) { "" } else { " (read only)" };
                (format!("{}{lock}", column.map(FixtureColumn::title).unwrap_or_default()), if text.is_empty() { "—".into() } else { text })
            }
            (0, _) => {
                let value = self.dmx_value(option, columns, (row, col));
                ("DMX value".into(), value.map_or("—".into(), |v| v.to_string()))
            }
            (1, View::Fixtures) => ("Column".into(), self.fixture_columns(option).get(col).map(|c| c.title()).unwrap_or_default()),
            (1, _) => ("Column".into(), if col == 0 { "ADDR".into() } else { col.to_string() }),
            (2, View::Fixtures) => ("Row".into(), self.show.fixtures.get(row).map(|f| f.label()).unwrap_or_default()),
            (2, _) => ("Row".into(), self.dmx_cell(option, columns, (row, 1)).map(|(u, a)| format!("{u}.{a:03}")).unwrap_or_default()),
            _ => ("Mode".into(), if self.sheet_hold { "Hold".into() } else { "Release".into() }),
        }
    }

    pub(super) fn sheet_number(&self, slot: usize) -> Option<(f32, f32, f32, f32)> {
        let (view, option, columns) = self.sheet_link_view()?;
        let (row, col) = self.sheet_cursor;
        if slot != 0 {
            return None;
        }
        if view == View::Fixtures {
            let fixture = self.show.fixtures.get(row)?;
            return match self.fixture_columns(option).get(col).copied()? {
                FixtureColumn::Channel(channel) if fixture.has(channel) && option & SHEET_DMX != 0 => Some((fixture.channel(channel) * 255.0, 0.0, 255.0, 1.0)),
                FixtureColumn::Channel(channel) if fixture.has(channel) => Some((fixture.channel(channel) * 100.0, 0.0, 100.0, 1.0)),
                FixtureColumn::Axis(axis) => Some((fixture.place.offset[axis], -100.0, 100.0, 0.05)),
                _ => None,
            };
        }
        let now = self.dmx_value(option, columns, (row, col))?;
        Some((now as f32, 0.0, 255.0, 1.0))
    }

    pub(super) fn sheet_turn(&mut self, slot: usize, steps: f32) {
        let Some((view, option, columns)) = self.sheet_link_view() else { return };
        let step = steps.signum() as i64 * (steps.abs().max(1.0) as i64);
        let (row, col) = self.sheet_cursor;
        match slot {
            0 => self.sheet_change(view, option, columns, steps),
            1 => self.sheet_move_to((row, (col as i64 + step).max(0) as usize)),
            2 => self.sheet_move_to(((row as i64 + step).max(0) as usize, col)),
            _ => {
                self.sheet_hold = !self.sheet_hold;
                self.sheet_backup = None;
                self.message = Ok(if self.sheet_hold { "Hold: changed values stay when the cell changes".into() } else { "Release: values go back when the cell changes".into() });
            }
        }
    }

    fn sheet_change(&mut self, view: View, option: u16, columns: usize, steps: f32) {
        let (row, col) = self.sheet_cursor;
        if self.refuse(self.sheets_locked(), "The sheets") {
            return;
        }
        if view == View::Fixtures {
            let Some(column) = self.fixture_columns(option).get(col).copied() else { return };
            let Some(fixture) = self.show.fixtures.get(row) else { return };
            let id = fixture.id;
            match column {
                FixtureColumn::Channel(channel) if fixture.has(channel) => {
                    let unit = if option & SHEET_DMX != 0 { 1.0 / 255.0 } else { 0.01 };
                    let level = (fixture.channel(channel) + steps * unit).clamp(0.0, 1.0);
                    self.sheet_backup_for(id);
                    self.show.set_fixture_channel(id, channel, level);
                    self.show.fresh = true;
                }
                FixtureColumn::Axis(axis) => {
                    self.sheet_backup_for(id);
                    if let Some(fixture) = self.show.fixtures.iter_mut().find(|f| f.id == id) {
                        fixture.place.offset[axis] += steps * 0.05;
                    }
                    self.show.fresh = true;
                }
                _ => self.message = Err(format!("{} is read only", column.title())),
            }
            return;
        }
        let Some((universe, address)) = self.dmx_cell(option, columns, (row, col)) else { return };
        match self.show.dmx_owner(universe, address) {
            Some((id, channel, false)) => {
                let now = self.dmx_value(option, columns, (row, col)).unwrap_or(0) as f32;
                let level = ((now + steps).clamp(0.0, 255.0)) / 255.0;
                self.sheet_backup_for(id);
                self.show.set_fixture_channel(id, channel, level);
                self.show.fresh = true;
            }
            Some((_, channel, true)) => self.message = Err(format!("{} fine follows its coarse channel", channel.name())),
            None => self.message = Err(format!("Nothing is patched at {universe}.{address:03}")),
        }
    }
}
