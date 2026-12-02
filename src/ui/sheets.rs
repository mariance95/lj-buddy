use egui::{Align, Layout, RichText, Sense, Stroke, Ui, vec2};
use egui_extras::{Column, TableBuilder};

use super::{Console, Target, level_bar};
use crate::screens::View;
use crate::effects::Channel;
use crate::show::{Attribute, DRAFT, Value};
use crate::theme::{DIM, GREEN, PANEL3, TEXT};

fn heading(ui: &mut Ui, title: &str) {
    ui.label(RichText::new(title).monospace().size(10.0).color(DIM));
}

fn percent(value: f32) -> String {
    format!("{:.0}%", value * 100.0)
}

impl Console {
    pub(super) fn sheet_options(&self, view: View) -> Vec<String> {
        match view {
            View::Fixtures => std::iter::once("All".to_string()).chain(self.show.groups.iter().map(|g| g.name.clone())).collect(),
            View::PresetSheet => Attribute::ALL.iter().map(|a| a.name().to_string()).collect(),
            View::EffectSheet => vec!["All".into(), "Running".into()],
            View::CueSheet if self.show.sequences.is_empty() => vec!["No sequence".into()],
            View::CueSheet => self.show.sequences.values().map(|s| s.name.clone()).collect(),
            View::SequenceSheet => vec!["All".into()],
            View::Clock => super::clock::CLOCK_FORMATS.iter().map(|f| f.to_string()).collect(),
            View::DmxSheet => {
                let universes = self.show.universes();
                if universes.is_empty() { vec!["Universe 1".into()] } else { universes.iter().map(|u| format!("Universe {u}")).collect() }
            }
            _ => Vec::new(),
        }
    }

    pub(super) fn sheet(&mut self, ui: &mut Ui, panel: usize, view: View, option: u16) {
        let options = self.sheet_options(view);
        let option = (option as usize).min(options.len().saturating_sub(1));
        ui.horizontal(|ui| {
            let text = RichText::new(format!("{}     ", options[option])).size(14.0).color(TEXT);
            let response = ui.add(egui::Button::new(text).fill(PANEL3).min_size(vec2(130.0, 34.0)));
            super::dropdown_arrow(ui.painter(), response.rect, DIM);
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
            ui.label(RichText::new("tap: next · hold: choose").size(11.0).color(DIM));
        });
        ui.add_space(4.0);
        ui.push_id(("sheet", panel), |ui| match view {
            View::Fixtures => self.fixtures(ui, option),
            View::PresetSheet => self.preset_sheet(ui, Attribute::ALL[option]),
            View::EffectSheet => self.effect_sheet(ui, option == 1),
            View::CueSheet => match self.show.sequences.values().nth(option) {
                Some(sequence) => cue_sheet(ui, sequence),
                None => empty_sheet(ui, &["CUE", "NAME", "RUN", "FADE", "DELAY"], "No cues yet"),
            },
            View::SequenceSheet => self.sequence_sheet(ui),
            View::DmxSheet => self.dmx_sheet(ui, option),
            _ => {}
        });
    }

    pub(super) fn sheet_choice(&mut self, panel: usize, choice: &str) {
        let Some(view) = self.screens[self.current].panels.get(panel).map(|p| p.view) else { return };
        if let Some(index) = self.sheet_options(view).iter().position(|o| o == choice) {
            self.screens[self.current].panels[panel].option = index as u16;
        }
    }

    fn fixtures(&mut self, ui: &mut Ui, option: usize) {
        let group = option.checked_sub(1).and_then(|i| self.show.groups.get(i)).map(|g| g.id);
        let list: Vec<usize> = (0..self.show.fixtures.len()).filter(|&i| group.is_none_or(|g| self.show.fixtures[i].group == g)).collect();
        let mut clicked = None;
        let mut started = None;
        let mut rows: Vec<(usize, egui::Rect)> = Vec::new();
        let mut effected: std::collections::BTreeMap<u32, Vec<Channel>> = std::collections::BTreeMap::new();
        for effect in self.show.effects.iter().filter(|e| e.running()) {
            let Some(run) = &effect.run else { continue };
            for layer in &effect.layers {
                let channels: &[Channel] = match layer.target {
                    crate::effects::Target::Channel(channel) => &[channel],
                    crate::effects::Target::Position => &[Channel::Pan, Channel::Tilt],
                    crate::effects::Target::ColourMix => &[Channel::Red],
                };
                for id in &run.fixtures {
                    effected.entry(*id).or_default().extend_from_slice(channels);
                }
            }
        }
        let programmer = self.show.programmer.clone();
        let status = |ui: &mut Ui, id: u32, channels: Option<&[Channel]>| {
            let cell = ui.max_rect();
            ui.painter().rect_stroke(cell, 0.0, Stroke::new(1.0, crate::theme::LINE), egui::StrokeKind::Inside);
            let Some(channels) = channels else { return };
            let any = channels.is_empty();
            let red = programmer.get(&id).is_some_and(|t| t.iter().any(|(c, m)| m.stored() && (any || channels.contains(c))));
            let pink = effected.get(&id).is_some_and(|list| list.iter().any(|c| any || channels.contains(c)));
            let bar = egui::Rect::from_min_size(cell.min + vec2(2.0, 1.0), vec2(cell.width() - 4.0, 3.0));
            match (red, pink) {
                (true, true) => {
                    let (left, right) = bar.split_left_right_at_fraction(0.5);
                    ui.painter().rect_filled(left, 1.0, crate::theme::RED);
                    ui.painter().rect_filled(right, 1.0, crate::theme::PINK);
                }
                (true, false) => {
                    ui.painter().rect_filled(bar, 1.0, crate::theme::RED);
                }
                (false, true) => {
                    ui.painter().rect_filled(bar, 1.0, crate::theme::PINK);
                }
                _ => {}
            }
        };
        let view = ui.available_rect_before_wrap();
        let mut table = TableBuilder::new(ui);
        if let Some((row, down)) = self.sheet_scroll.take() {
            table = table.scroll_to_row(row, Some(if down { Align::Max } else { Align::Min }));
        }
        table
            .striped(true)
            .sense(Sense::click_and_drag())
            .cell_layout(Layout::left_to_right(Align::Center))
            .column(Column::exact(40.0))
            .column(Column::initial(100.0).at_least(70.0))
            .column(Column::initial(64.0).at_least(56.0))
            .column(Column::initial(100.0).at_least(70.0))
            .column(Column::initial(120.0).at_least(100.0))
            .column(Column::exact(46.0))
            .column(Column::exact(46.0))
            .column(Column::remainder().at_least(70.0))
            .header(20.0, |mut header| {
                for title in ["ID", "NAME", "PATCH", "TYPE", "DIM", "PAN", "TILT", "COLOUR"] {
                    header.col(|ui| heading(ui, title));
                }
            })
            .body(|body| {
                body.rows(32.0, list.len(), |mut row| {
                    let position = row.index();
                    let fixture = &self.show.fixtures[list[position]];
                    row.set_selected(self.show.is_selected(fixture.id));
                    let id = fixture.id;
                    row.col(|ui| {
                        status(ui, id, None);
                        let module = fixture.typed.as_ref().is_some_and(|t| t.parent.is_some());
                        ui.label(RichText::new(fixture.label()).monospace().color(if module { DIM } else { TEXT }));
                    });
                    row.col(|ui| {
                        status(ui, id, Some(&[]));
                        ui.label(&fixture.name);
                    });
                    row.col(|ui| {
                        status(ui, id, None);
                        let patch = fixture.patch.map(|p| p.label()).unwrap_or_else(|| "—".into());
                        ui.label(RichText::new(patch).monospace().color(DIM));
                    });
                    row.col(|ui| {
                        status(ui, id, None);
                        ui.label(RichText::new(fixture.type_label()).color(DIM));
                    });
                    row.col(|ui| {
                        status(ui, id, Some(&[Channel::Dimmer]));
                        level_bar(ui, fixture.dimmer);
                        ui.label(RichText::new(percent(fixture.dimmer)).monospace());
                    });
                    for (value, channel) in [(fixture.pan, Channel::Pan), (fixture.tilt, Channel::Tilt)] {
                        row.col(|ui| {
                            status(ui, id, Some(&[channel]));
                            let text = if fixture.has(channel) { percent(value) } else { "—".into() };
                            ui.label(RichText::new(text).monospace().color(DIM));
                        });
                    }
                    row.col(|ui| {
                        status(ui, id, Some(&[Channel::Red, Channel::Green, Channel::Blue]));
                        let (rect, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
                        ui.painter().rect_filled(rect, 2.0, fixture.colour.rgb);
                        ui.label(&fixture.colour.name);
                    });
                    let response = row.response();
                    rows.push((position, response.rect));
                    if response.clicked() {
                        clicked = Some(fixture.id);
                    }
                    if response.drag_started() {
                        started = Some(position);
                    }
                });
            });

        if let Some(id) = clicked {
            self.show.toggle(id);
        }
        if started.is_some() {
            self.sheet_anchor = started;
        }
        let Some(anchor) = self.sheet_anchor else { return };
        if !ui.input(|i| i.pointer.any_down()) {
            self.sheet_anchor = None;
            return;
        }
        let Some(pos) = ui.input(|i| i.pointer.interact_pos()) else { return };
        let shown: Vec<&(usize, egui::Rect)> = rows.iter().filter(|(_, rect)| rect.bottom() <= view.bottom() + 1.0).collect();
        let mut hovered = rows.iter().find(|(_, rect)| pos.y >= rect.top() && pos.y < rect.bottom() && rect.bottom() <= view.bottom() + 1.0).map(|&(index, _)| index);
        if let (Some(first), Some(last)) = (shown.first(), shown.last()) {
            if pos.y >= view.bottom() - 14.0 || pos.y >= last.1.bottom() {
                let next = (last.0 + 1).min(list.len().saturating_sub(1));
                self.sheet_scroll = Some((next, true));
                hovered = Some(next);
                ui.ctx().request_repaint();
            } else if pos.y < first.1.top() + 4.0 {
                let previous = first.0.saturating_sub(1);
                self.sheet_scroll = Some((previous, false));
                hovered = Some(previous);
                ui.ctx().request_repaint();
            }
        }
        if let Some(current) = hovered
            && anchor < list.len()
        {
            let (from, to) = (anchor.min(current), anchor.max(current));
            let ids: Vec<u32> = list[from..=to].iter().map(|&i| self.show.fixtures[i].id).collect();
            self.show.select(&ids);
        }
    }

    fn preset_sheet(&self, ui: &mut Ui, attribute: Attribute) {
        let presets: Vec<_> = self.show.pool(attribute).presets.iter().collect();
        if presets.is_empty() {
            ui.label(RichText::new(format!("No {} presets stored", attribute.name())).color(DIM));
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
                        ui.label(RichText::new(dimmer.map_or("—".into(), percent)).monospace().color(DIM));
                    });
                    row.col(|ui| {
                        let text = position.map_or("—".into(), |(pan, tilt)| format!("P {} T {}", percent(pan), percent(tilt)));
                        ui.label(RichText::new(text).monospace().color(DIM));
                    });
                    row.col(|ui| match colour {
                        Some(colour) => {
                            let (rect, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
                            ui.painter().rect_filled(rect, 2.0, colour.rgb);
                            ui.label(&colour.name);
                        }
                        None => {
                            ui.label(RichText::new("—").color(DIM));
                        }
                    });
                });
            });
    }

    fn effect_sheet(&self, ui: &mut Ui, running_only: bool) {
        let effects: Vec<_> = self.show.effects.iter().filter(|e| e.id != DRAFT && (!running_only || e.running())).collect();
        if effects.is_empty() {
            ui.label(RichText::new(if running_only { "No effects running" } else { "No effects stored" }).color(DIM));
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
                            let colour = if i == 1 { TEXT } else { DIM };
                            ui.label(RichText::new(text).monospace().color(colour));
                        });
                    }
                    row.col(|ui| {
                        let (text, colour) = if effect.running() { ("Running", GREEN) } else { ("Off", DIM) };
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
                        ui.label(RichText::new(text).monospace().color(if i == 1 { TEXT } else { DIM }));
                    });
                }
            });
        });
}

impl Console {
    fn dmx_sheet(&self, ui: &mut Ui, option: usize) {
        let universe = self.show.universes().get(option).copied().unwrap_or(1);
        let looks = self.live(ui.input(|i| i.time));
        let values = self.show.dmx(&looks).remove(&universe).unwrap_or_else(|| vec![0; crate::show::UNIVERSE_SIZE as usize]);
        TableBuilder::new(ui)
            .striped(true)
            .cell_layout(Layout::left_to_right(Align::Center))
            .column(Column::exact(64.0))
            .columns(Column::remainder().at_least(34.0), 10)
            .header(20.0, |mut header| {
                header.col(|ui| heading(ui, "CHANNEL"));
                for column in 1..=10 {
                    header.col(|ui| heading(ui, &format!("+{}", column - 1)));
                }
            })
            .body(|body| {
                body.rows(24.0, values.len().div_ceil(10), |mut row| {
                    let first = row.index() * 10;
                    row.col(|ui| {
                        ui.label(RichText::new(format!("{universe}.{:03}", first + 1)).monospace().color(DIM));
                    });
                    for offset in 0..10 {
                        row.col(|ui| {
                            if let Some(value) = values.get(first + offset) {
                                let colour = if *value > 0 { GREEN } else { DIM.gamma_multiply(0.6) };
                                ui.label(RichText::new(value.to_string()).monospace().color(colour));
                            }
                        });
                    }
                });
            });
    }

    fn sequence_sheet(&self, ui: &mut Ui) {
        let sequences: Vec<_> = self.show.sequences.values().collect();
        if sequences.is_empty() {
            ui.label(RichText::new("No sequences yet. Store the programmer on an executor to make one.").color(DIM));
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
                            let colour = if i == 4 && running.is_some() { GREEN } else if i == 1 { TEXT } else { DIM };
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
            ui.add_sized(vec2(110.0, 18.0), egui::Label::new(RichText::new(*title).monospace().size(10.0).color(DIM)));
        }
    });
    ui.separator();
    ui.label(RichText::new(note).color(DIM));
}
