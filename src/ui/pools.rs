use egui::{Align2, Color32, FontId, Id, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};

use super::programmer::Function;
use super::setup::{Entry, Field};
use super::{Action, Console, Menu, Target};
use crate::screens::{self, PoolKind};
use crate::show::{Attribute, Drawing, POOL_SIZE, PresetMode, Value};
use crate::theme::{ACCENT, BG, DIM, GREEN, LINE, PANEL2, PANEL3, TEXT};

/// Bit of a pool window's option: hide the names in its slots.
pub(super) const POOL_NO_LABEL: u16 = 1;
/// Bits of a pool window's option: its font size (0 default, 1 small, 2 large).
const POOL_FONT_SHIFT: u16 = 4;
/// Bit of a pool window's option: empty places are not drawn (they show while Store, Copy… waits).
pub(super) const POOL_HIDE_EMPTY: u16 = 1 << 6;
/// Bit of a pool window's option: a list of rows instead of squares.
pub(super) const POOL_SHEET: u16 = 1 << 7;

const FONT_SIZES: [&str; 3] = ["Default", "Small", "Large"];

fn font_size(option: u16) -> usize {
    ((option >> POOL_FONT_SHIFT) & 3).min(2) as usize
}

fn font_scale(option: u16) -> f32 {
    [1.0, 0.85, 1.3][font_size(option)]
}

/// What a tap on a pool window does.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum CallMode {
    /// Groups select; presets select their fixtures first when nothing is selected, then apply; effects and macros run.
    Normal,
    /// Only selects the fixtures of the object, never runs it.
    Select,
    /// Runs at once: a preset applies on the first tap.
    FastCall,
    /// A second tap takes it back out: the preset off the programmer, the effect off, the group out of the selection.
    Toggle,
    /// On while held, off on release.
    Flash,
    /// A group adds to the selection instead of replacing it.
    Additive,
}

impl CallMode {
    pub(super) const ALL: [CallMode; 6] = [CallMode::Normal, CallMode::Select, CallMode::FastCall, CallMode::Toggle, CallMode::Flash, CallMode::Additive];

    pub(super) fn name(self) -> &'static str {
        match self {
            CallMode::Normal => "Normal",
            CallMode::Select => "Select",
            CallMode::FastCall => "Fast Call",
            CallMode::Toggle => "Toggle",
            CallMode::Flash => "Flash",
            CallMode::Additive => "Additive",
        }
    }

    /// Kept in bits 1 to 3 of the pool window's option.
    pub(super) fn of(option: u16) -> Self {
        Self::ALL.get(((option >> 1) & 7) as usize).copied().unwrap_or(CallMode::Normal)
    }

    fn put(self, option: u16) -> u16 {
        (option & !(7 << 1)) | ((self as u16) << 1)
    }
}

/// Copies (or moves, swapping with what was there) one place of a pool kept as a map.
fn swap_in<T: Clone>(map: &mut std::collections::BTreeMap<u16, T>, from: u16, to: u16, moving: bool) -> bool {
    let Some(item) = map.get(&from).cloned() else { return false };
    let previous = map.insert(to, item);
    if moving {
        match previous {
            Some(previous) => map.insert(from, previous),
            None => map.remove(&from),
        };
    }
    true
}

/// Red, green and blue, then hue, saturation and brightness: the same colour in sliders.
fn colour_sliders(ui: &mut Ui, colour: Color32) -> Color32 {
    use egui::ecolor::Hsva;
    ui.spacing_mut().slider_width = 220.0;
    ui.spacing_mut().interact_size.y = 30.0;
    ui.spacing_mut().item_spacing.y = 6.0;
    let mut rgb = [colour.r(), colour.g(), colour.b()];
    let before = rgb;
    for (index, name) in ["Red", "Green", "Blue"].into_iter().enumerate() {
        ui.add(egui::Slider::new(&mut rgb[index], 0..=255).text(name));
    }
    let mut out = if rgb != before { Color32::from_rgb(rgb[0], rgb[1], rgb[2]) } else { colour };
    let hsva = Hsva::from(out);
    // The sliders show whole numbers and round to them each frame: only a real move changes the color,
    // since going through HSB and back would shift it.
    let mut hsb = [(hsva.h * 360.0).round(), (hsva.s * 100.0).round(), (hsva.v * 100.0).round()];
    let start = hsb;
    for (index, (name, max)) in [("Hue", 360.0), ("Saturation", 100.0), ("Brightness", 100.0)].into_iter().enumerate() {
        ui.add(egui::Slider::new(&mut hsb[index], 0.0..=max).text(name).fixed_decimals(0));
    }
    if hsb.iter().zip(start).any(|(a, b)| (a - b).abs() >= 0.5) {
        out = Hsva::new(hsb[0] / 360.0, hsb[1] / 100.0, hsb[2] / 100.0, 1.0).into();
    }
    out
}

/// An option of the pool window options: its name over On and Off.
fn on_off(ui: &mut Ui, name: &str, on: bool) -> Option<bool> {
    let mut picked = None;
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.label(egui::RichText::new(name.to_uppercase()).monospace().color(DIM()));
        ui.horizontal(|ui| {
            for (value, text) in [(true, "On"), (false, "Off")] {
                let response = super::option_button(ui, on == value, text, vec2(60.0, 40.0));
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{name} {text}")));
                if response.clicked() {
                    picked = Some(value);
                }
            }
        });
    });
    picked
}

pub(super) fn pool_title(kind: PoolKind) -> &'static str {
    match kind {
        PoolKind::Preset(attribute) => attribute.name(),
        PoolKind::Groups => "Groups",
        PoolKind::Effects => "Effects",
        PoolKind::Pages => "Pages",
        PoolKind::Sequences => "Sequences",
        PoolKind::Views => "Views",
        PoolKind::Stages => "Stage Views",
        PoolKind::Actions => "Actions",
        PoolKind::Icons => "Icons",
        PoolKind::Filters => "Filters",
        PoolKind::Worlds => "Worlds",
        PoolKind::Tricks => "LJTricks",
        PoolKind::Timers => "Timers",
        PoolKind::Agenda => "Agenda",
        PoolKind::Profiles => "DMX Profiles",
        PoolKind::Images => "Images",
        PoolKind::Gels => "Gels",
        PoolKind::Timecode => "Timecode",
    }
}

fn colour_field(ui: &mut Ui, colour: Color32) -> Color32 {
    colour_field_sized(ui, colour, 260.0)
}

pub(super) fn colour_field_sized(ui: &mut Ui, colour: Color32, side: f32) -> Color32 {
    use egui::ecolor::Hsva;
    let mut hsva = Hsva::from(colour);
    let mut touched = false;
    let (square, response) = ui.allocate_exact_size(vec2(side, side), Sense::click_and_drag());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, "Colour field"));
    let mut mesh = egui::Mesh::default();
    let steps = 24;
    for i in 0..=steps {
        for j in 0..=steps {
            let (s, v) = (i as f32 / steps as f32, 1.0 - j as f32 / steps as f32);
            mesh.colored_vertex(square.min + vec2(s * square.width(), (1.0 - v) * square.height()), Hsva::new(hsva.h, s, v, 1.0).into());
        }
    }
    for i in 0..steps {
        for j in 0..steps {
            let a = (i * (steps + 1) + j) as u32;
            let b = a + steps as u32 + 1;
            mesh.add_triangle(a, b, a + 1);
            mesh.add_triangle(b, b + 1, a + 1);
        }
    }
    ui.painter().add(egui::Shape::mesh(mesh));
    if let Some(pos) = response.interact_pointer_pos() {
        touched = true;
        hsva.s = ((pos.x - square.left()) / square.width()).clamp(0.0, 1.0);
        hsva.v = 1.0 - ((pos.y - square.top()) / square.height()).clamp(0.0, 1.0);
    }
    ui.painter().circle_stroke(square.min + vec2(hsva.s * square.width(), (1.0 - hsva.v) * square.height()), 7.0, Stroke::new(2.0, Color32::WHITE));

    let (bar, response) = ui.allocate_exact_size(vec2(32.0, side), Sense::click_and_drag());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, "Hue"));
    let segments = 36;
    for i in 0..segments {
        let y = bar.top() + i as f32 / segments as f32 * bar.height();
        let part = Rect::from_min_size(egui::pos2(bar.left(), y), vec2(bar.width(), bar.height() / segments as f32 + 1.0));
        ui.painter().rect_filled(part, crate::theme::round(0.0), Color32::from(Hsva::new(i as f32 / segments as f32, 1.0, 1.0, 1.0)));
    }
    if let Some(pos) = response.interact_pointer_pos() {
        touched = true;
        hsva.h = ((pos.y - bar.top()) / bar.height()).clamp(0.0, 0.999);
    }
    let y = bar.top() + hsva.h * bar.height();
    ui.painter().rect_stroke(Rect::from_center_size(egui::pos2(bar.center().x, y), vec2(bar.width() + 4.0, 6.0)), crate::theme::round(2.0), Stroke::new(2.0, Color32::WHITE), StrokeKind::Outside);
    if touched { hsva.into() } else { colour }
}

pub(super) fn ink_for(colour: Color32) -> Color32 {
    let light = 0.299 * colour.r() as f32 + 0.587 * colour.g() as f32 + 0.114 * colour.b() as f32;
    if light > 140.0 { Color32::BLACK } else { Color32::WHITE }
}

pub(super) fn style_key(kind: PoolKind, number: u16) -> String {
    format!("{} {number}", pool_name(kind))
}

pub(super) fn draw_style(painter: &egui::Painter, rect: Rect, drawing: &Drawing) {
    for line in &drawing.lines {
        let points: Vec<egui::Pos2> = line.points.iter().map(|&(x, y)| rect.min + vec2(x * rect.width(), y * rect.height())).collect();
        let colour = Color32::from_rgb(line.colour[0], line.colour[1], line.colour[2]);
        let width = line.width * rect.width() / 100.0;
        if points.len() == 1 {
            painter.circle_filled(points[0], width / 2.0, colour);
        } else {
            painter.add(egui::Shape::line(points, Stroke::new(width.max(1.0), colour)));
        }
    }
}

pub(super) fn pool_name(kind: PoolKind) -> &'static str {
    match kind {
        PoolKind::Preset(attribute) => attribute.name(),
        PoolKind::Groups => "Group",
        PoolKind::Effects => "Effect",
        PoolKind::Pages => "Page",
        PoolKind::Sequences => "Sequence",
        PoolKind::Views => "View",
        PoolKind::Stages => "Stage",
        PoolKind::Actions => "Action",
        PoolKind::Icons => "Icon",
        PoolKind::Filters => "Filter",
        PoolKind::Worlds => "World",
        PoolKind::Tricks => "LJTrick",
        PoolKind::Timers => "Timer",
        PoolKind::Agenda => "Agenda",
        PoolKind::Profiles => "Profile",
        PoolKind::Images => "Image",
        PoolKind::Gels => "Gel",
        PoolKind::Timecode => "Timecode",
    }
}

pub(super) struct Slot {
    pub(super) name: String,
    swatch: Option<Color32>,
    pub(super) lit: bool,
    pub(super) links: Vec<u32>,
    applied: bool,
    badge: Option<(&'static str, usize)>,
    relative: Option<bool>,
    /// Large text in the middle: the time of a timer or a timecode show.
    info: Option<String>,
    /// A picture of the Images pool.
    picture: Option<u16>,
}

impl Slot {
    fn plain(name: String, lit: bool) -> Self {
        Self { name, swatch: None, lit, links: Vec::new(), applied: false, badge: None, relative: None, info: None, picture: None }
    }
}

impl Console {
    pub(super) fn pool_colour(&self, kind: PoolKind) -> Color32 {
        self.show.pool_colours.get(pool_title(kind)).map_or(ACCENT, |c| Color32::from_rgb(c[0], c[1], c[2]))
    }

    pub(super) fn pool_colour_dialog(&mut self, ctx: &egui::Context) {
        let Some((kind, index)) = self.colour_picker else { return };
        let Some(panel) = self.screens[self.current].panels.get(index).filter(|p| p.view.pool() == Some(kind)).cloned() else {
            self.colour_picker = None;
            return;
        };
        let mut colour = self.pool_colour(kind);
        let before = colour;
        let mut close = false;
        let mut reset = false;
        let mut defaults = None;
        let mut option = panel.option;
        let attribute = if let PoolKind::Preset(attribute) = kind { Some(attribute) } else { None };
        let mut store = attribute.map(|a| self.show.pool(a).store.clone());
        let store_before = store.clone();
        let mut remove_window = false;
        let title = format!("{} Options", pool_title(kind));
        let bar = |ui: &mut Ui| {
            close = super::close_x(ui);
            let remove = ui.add(egui::Button::new(egui::RichText::new("Close window").size(14.0).color(TEXT())).fill(crate::theme::RED).min_size(vec2(120.0, 44.0)));
            if remove.clicked() {
                remove_window = true;
            }
            if ui.add(egui::Button::new(egui::RichText::new("Load from Default").size(14.0)).min_size(vec2(140.0, 44.0))).clicked() {
                defaults = Some(false);
            }
            if ui.add(egui::Button::new(egui::RichText::new("Save to Default").size(14.0)).min_size(vec2(130.0, 44.0))).clicked() {
                defaults = Some(true);
            }
        };
        let modal = super::options_modal(ctx, "pool-colour", &title, 900.0, bar, |ui| {
                ui.horizontal_top(|ui| {
                    colour = colour_field(ui, colour);
                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        egui::Grid::new("pool-swatches").spacing(vec2(6.0, 6.0)).show(ui, |ui| {
                            for (index, preset) in super::history::PALETTE.iter().enumerate() {
                                let swatch = Color32::from_rgb(preset[0], preset[1], preset[2]);
                                let (rect, response) = ui.allocate_exact_size(vec2(51.0, 44.0), Sense::click());
                                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Swatch {}", index + 1)));
                                ui.painter().rect(rect, crate::theme::round(4.0), swatch, Stroke::new(if swatch == colour { 2.0 } else { 1.0 }, if swatch == colour { Color32::WHITE } else { LINE() }), StrokeKind::Inside);
                                if response.clicked() {
                                    colour = swatch;
                                }
                                if index % 2 == 1 {
                                    ui.end_row();
                                }
                            }
                        });
                    });
                    ui.add_space(12.0);
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new("FRAME COLOR").monospace().color(DIM()));
                        colour = colour_sliders(ui, colour);
                        ui.add_space(6.0);
                        if ui.add(egui::Button::new(egui::RichText::new("Reset Colors").size(14.0)).min_size(vec2(140.0, 40.0))).clicked() {
                            reset = true;
                        }
                    });
                });
                ui.add_space(14.0);
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 18.0;
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 6.0;
                        ui.label(egui::RichText::new("CALL MODE").monospace().color(DIM()));
                        let names: Vec<String> = CallMode::ALL.iter().map(|m| m.name().to_string()).collect();
                        let current = CallMode::ALL.iter().position(|m| *m == CallMode::of(option));
                        if let Some(index) = super::hold_combo(ui, "Call Mode", &names, current, 140.0) {
                            option = CallMode::ALL[index].put(option);
                        }
                    });
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 6.0;
                        ui.label(egui::RichText::new("FONT SIZE").monospace().color(DIM()));
                        let names: Vec<String> = FONT_SIZES.iter().map(|n| n.to_string()).collect();
                        if let Some(index) = super::hold_combo(ui, "Font Size", &names, Some(font_size(option)), 120.0) {
                            option = (option & !(3 << POOL_FONT_SHIFT)) | ((index as u16) << POOL_FONT_SHIFT);
                        }
                    });
                    if let Some(on) = on_off(ui, "Show Label", option & POOL_NO_LABEL == 0) {
                        option = if on { option & !POOL_NO_LABEL } else { option | POOL_NO_LABEL };
                    }
                    if let Some(on) = on_off(ui, "Show Empty", option & POOL_HIDE_EMPTY == 0) {
                        option = if on { option & !POOL_HIDE_EMPTY } else { option | POOL_HIDE_EMPTY };
                    }
                    if let Some(on) = on_off(ui, "Sheet Style", option & POOL_SHEET != 0) {
                        option = if on { option | POOL_SHEET } else { option & !POOL_SHEET };
                    }
                });
                if let (Some(store), Some(attribute)) = (store.as_mut(), attribute) {
                    ui.add_space(14.0);
                    ui.label(egui::RichText::new("STORE OPTIONS").monospace().color(ACCENT));
                    ui.add_space(6.0);
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 18.0;
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 6.0;
                            ui.label(egui::RichText::new("PRESET MODE").monospace().color(DIM()));
                            let names: Vec<String> = PresetMode::ALL.iter().map(|m| m.name().to_string()).collect();
                            let current = PresetMode::ALL.iter().position(|m| *m == store.mode);
                            if let Some(index) = super::hold_combo(ui, "Preset Mode", &names, current, 140.0) {
                                store.mode = PresetMode::ALL[index];
                            }
                        });
                        if let Some(on) = on_off(ui, "Embedded", store.embedded) {
                            store.embedded = on;
                        }
                        if let Some(on) = on_off(ui, "Keep Activation", store.keep_activation) {
                            store.keep_activation = on;
                        }
                    });
                    if attribute == Attribute::All {
                        ui.add_space(8.0);
                        ui.label(egui::RichText::new("STORE FILTER").monospace().color(DIM()));
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            for kept in Attribute::ALL.into_iter().skip(1) {
                                let on = !store.filter_out.contains(&kept);
                                let response = super::option_button(ui, on, kept.name(), vec2(92.0, 40.0));
                                response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, format!("Filter {}", kept.name())));
                                if response.clicked() {
                                    if on {
                                        store.filter_out.push(kept);
                                    } else {
                                        store.filter_out.retain(|a| *a != kept);
                                    }
                                }
                            }
                        });
                    }
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new("Auto: selective with fixtures selected, universal with none. Selective: only for its fixtures. Global: for every fixture of the same type. Universal: for any fixture. Embedded: values that came from another preset stay linked to it. Keep Activation: after Store the programmer keeps the values, linked to the new preset; off takes them out.").size(12.0).color(DIM()));
                }
                ui.add_space(8.0);
                let mode = match CallMode::of(option) {
                    CallMode::Normal => "Normal: a group selects (+ or - before it adds or takes out), a preset or a selective effect selects its fixtures first, the next tap applies or runs it; actions run.",
                    CallMode::Select => "Select: a tap only selects the fixtures of the object, it never runs it.",
                    CallMode::FastCall => "Fast Call: a preset applies on the first tap, to its own fixtures when none are selected.",
                    CallMode::Toggle => "Toggle: a second tap takes it back: the preset off the programmer, the effect off, the group out of the selection.",
                    CallMode::Flash => "Flash: on while held, off on release.",
                    CallMode::Additive => "Additive: each group tapped adds to the selection, no + needed.",
                };
                ui.label(egui::RichText::new(mode).size(12.0).color(DIM()));
        });
        let key = pool_title(kind).to_string();
        if reset {
            self.show.pool_colours.remove(&key);
        } else if colour != before {
            self.show.pool_colours.insert(key, [colour.r(), colour.g(), colour.b()]);
        }
        if option != panel.option {
            self.screens[self.current].panels[index].option = option;
        }
        if let (Some(store), Some(attribute)) = (store, attribute)
            && Some(&store) != store_before.as_ref()
        {
            self.show.pool_mut(attribute).store = store;
        }
        let name = panel.view.name();
        match defaults {
            Some(true) => {
                let saved = &self.screens[self.current].panels[index];
                self.show.window_defaults.insert(name.to_string(), (saved.option, saved.columns));
                self.message = Ok(format!("These options are the default for new {name} windows"));
            }
            Some(false) => {
                let (option, columns) = self.show.window_defaults.get(name).copied().unwrap_or_default();
                let target = &mut self.screens[self.current].panels[index];
                target.option = option;
                target.columns = columns;
                self.message = Ok(format!("Default options loaded for {name}"));
            }
            None => {}
        }
        if remove_window && !self.refuse(self.screen_locked(self.current), format!("Screen {}.{}", self.page, self.current + 1)) {
            self.checkpoint();
            self.screens[self.current].panels.remove(index);
            self.colour_picker = None;
            self.message = Ok(format!("{name} closed"));
            return;
        }
        if close || modal.should_close() {
            self.colour_picker = None;
        }
    }

    pub(super) fn slot(&self, kind: PoolKind, number: u16) -> Option<Slot> {
        match kind {
            PoolKind::Preset(attribute) => self.show.pool(attribute).presets.get(&number).map(|preset| Slot {
                name: preset.name.clone(),
                swatch: match &preset.value {
                    Value::Colour(colour) => Some(colour.rgb),
                    Value::All { colour, .. } => Some(colour.rgb),
                    _ => None,
                },
                lit: false,
                links: preset.fixtures.clone(),
                applied: self.show.preset_count(attribute, number) > 0,
                badge: Some((preset.scope(), self.show.preset_count(attribute, number))),
                relative: None,
                info: None,
                picture: None,
            }),
            PoolKind::Groups => self.show.pool_groups.get(&(number as u32)).map(|g| Slot { links: g.fixtures.clone(), ..Slot::plain(g.name.clone(), false) }),
            PoolKind::Effects => self.show.effect(number as u32).map(|e| {
                let links = if e.scope == crate::effects::Scope::Selective { e.fixtures.clone() } else { Vec::new() };
                let active = e.run.as_ref().filter(|r| r.released.is_none()).map_or(0, |r| r.fixtures.len());
                Slot { links, badge: Some((if e.scope == crate::effects::Scope::Selective { "S" } else { "U" }, active)), relative: Some(e.relative), ..Slot::plain(e.name.clone(), e.running()) }
            }),
            PoolKind::Views => self.show.views.get(&number).map(|v| Slot { links: v.fixtures.keys().copied().collect(), ..Slot::plain(v.name.clone(), self.current_view == Some(number)) }),
            PoolKind::Stages => self.show.stages.get(&number).map(|s| Slot { links: s.places.keys().copied().collect(), ..Slot::plain(s.name.clone(), self.show.active_stage() == Some(number)) }),
            PoolKind::Pages => self.pages.get(&number).map(|p| Slot::plain(p.name.clone(), number == self.page)),
            PoolKind::Actions => self.show.actions.get(&number).map(|a| Slot::plain(a.name.clone(), false)),
            PoolKind::Icons => self.show.icons.get(&number).map(|i| Slot::plain(i.name.clone(), false)),
            PoolKind::Filters => self.show.filters.get(&number).map(|f| Slot::plain(f.name.clone(), self.show.active_filter == Some(number))),
            PoolKind::Worlds => self.show.worlds.get(&number).map(|w| Slot { links: w.fixtures.clone(), ..Slot::plain(w.name.clone(), self.show.active_world == Some(number)) }),
            PoolKind::Tricks => self.show.tricks.get(&number).map(|t| Slot::plain(t.name.clone(), self.show.active_trick == Some(number))),
            PoolKind::Timers => self.show.timers.get(&number).map(|t| Slot {
                info: Some(crate::extras::clock_text(t.shown(self.now))),
                badge: Some((if t.countdown { "C" } else { "S" }, 0)),
                ..Slot::plain(t.name.clone(), t.started.is_some())
            }),
            PoolKind::Agenda => self.show.agenda.get(&number).map(|a| Slot { info: Some(a.time.clone()), ..Slot::plain(a.name.clone(), a.enabled) }),
            PoolKind::Profiles => self.show.profiles.get(&number).map(|p| {
                let links: Vec<u32> = self.show.profile_links.iter().filter(|(_, n)| **n == number).map(|(id, _)| *id).collect();
                Slot { info: Some(p.curve.name().to_string()), badge: Some(("", links.len())), links, ..Slot::plain(p.name.clone(), false) }
            }),
            PoolKind::Images => self.show.images.get(&number).map(|i| {
                let shown = self.current_view.and_then(|v| self.show.views.get(&v)).is_some_and(|v| v.options.background_image == number);
                Slot { picture: Some(number), ..Slot::plain(i.name.clone(), shown) }
            }),
            PoolKind::Gels => self.show.gels.get(&number).map(|g| Slot { swatch: Some(Color32::from_rgb(g.rgb[0], g.rgb[1], g.rgb[2])), ..Slot::plain(g.name.clone(), false) }),
            PoolKind::Timecode => self.show.timecodes.get(&number).map(|t| {
                let ours = self.tc.show == Some(number);
                let time = if ours { self.tc.position(self.now) } else { t.length() };
                let mark = if ours && self.tc.recording { "REC " } else { "" };
                Slot { info: Some(format!("{mark}{}", crate::extras::clock_text(time))), badge: Some(("", t.events.len())), ..Slot::plain(t.name.clone(), self.tc.active(number)) }
            }),
            PoolKind::Sequences => self.show.sequences.get(&(number as u32)).map(|s| {
                let mut links: Vec<u32> = s.cues.iter().flat_map(|c| c.values.keys().copied()).collect();
                links.sort_unstable();
                links.dedup();
                let lit = self.pages.iter().any(|(page, p)| {
                    p.executors.iter().any(|(index, e)| e.assignment == crate::playback::Assignment::Sequence(number as u32) && self.exec_state(*page, *index).shown())
                });
                Slot { links, ..Slot::plain(s.name.clone(), lit) }
            }),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn pool(&mut self, ui: &mut Ui, id: Id, rect: Rect, cell: Vec2, panel: &screens::Panel, kind: PoolKind, actions: &mut Vec<Action>) -> Response {
        let body = ui.interact(rect, id.with("scroll"), Sense::drag());
        let a = panel.area;
        let tint = self.pool_colour(kind);
        let painter = ui.painter().clone();
        painter.rect(rect, crate::theme::round(6.0), tint.gamma_multiply(0.28), Stroke::new(2.0, tint), StrokeKind::Inside);
        let first = panel.scroll as u32 * a.w as u32;
        self.pool_slots(ui, id, rect.shrink(2.0), (a.w, a.h), cell, first, true, panel.option, kind, actions);
        if a.w == 1 && a.h == 1 {
            // A pool one square big is a button: a darker arrow in the middle of the side it opens to.
            let area = self.grid_rect;
            let button = Rect::from_min_size(area.min + vec2(a.x as f32 * cell.x, a.y as f32 * cell.y), cell);
            let (_, way) = pool_popup_place(area, button, cell);
            let dark = Color32::from_rgb((tint.r() as f32 * 0.45) as u8, (tint.g() as f32 * 0.45) as u8, (tint.b() as f32 * 0.45) as u8);
            let (along, across) = (way * 7.0, vec2(-way.y, way.x) * 7.0);
            let tip = rect.center() + vec2(way.x * (rect.width() / 2.0 - 4.0), way.y * (rect.height() / 2.0 - 4.0));
            let base = tip - along;
            painter.add(egui::Shape::convex_polygon(vec![tip, base + across, base - across], dark, Stroke::NONE));
        }
        body
    }

    /// The grid of a pool that opens from a pool one square big: 5 by 5 places, over the other windows.
    pub(super) fn pool_popup_area(&mut self, ui: &mut Ui, area: Rect, cell: Vec2, index: usize, panel: &screens::Panel, actions: &mut Vec<Action>) {
        let Some(kind) = panel.view.pool() else { return };
        const SIDE: u8 = 5;
        let place = pool_popup_cell(cell);
        let size = place * SIDE as f32 + Vec2::splat(8.0);
        let button = Rect::from_min_size(area.min + vec2(panel.area.x as f32 * cell.x, panel.area.y as f32 * cell.y), cell);
        let (rect, _) = pool_popup_place(area, button, cell);
        let tint = self.pool_colour(kind);
        let id = Id::unique(("pool-popup", self.current, index));
        let max = (POOL_SIZE as u32).div_ceil(SIDE as u32).saturating_sub(SIDE as u32) as u16;
        let mut scroll = panel.scroll.min(max);
        egui::Area::new(id).order(egui::Order::Foreground).fixed_pos(rect.min).show(ui.ctx(), |ui| {
            let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Window, true, format!("{} grid", pool_title(kind))));
            ui.painter().add(egui::epaint::Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(160) }.as_shape(rect, 6.0));
            ui.painter().rect(rect, crate::theme::round(6.0), BG(), Stroke::new(2.0, tint), StrokeKind::Inside);
            self.pool_slots(ui, id, rect.shrink(4.0), (SIDE, SIDE), place, scroll as u32 * SIDE as u32, false, panel.option, kind, actions);
            if response.contains_pointer() || ui.rect_contains_pointer(rect) {
                let delta: f32 = ui.input(|i| i.raw.events.iter().map(|e| if let egui::Event::MouseWheel { delta, .. } = e { delta.y } else { 0.0 }).sum());
                if delta.abs() > 0.5 {
                    scroll = if delta > 0.0 { scroll.saturating_sub(1) } else { (scroll + 1).min(max) };
                }
            }
        });
        if scroll != panel.scroll {
            actions.push(Action::SetScroll(index, scroll));
        }
        self.pool_popup_rect = Some(rect);
    }

    /// The places of a pool laid out in `inner`: with `title` the first is the pool's name.
    #[allow(clippy::too_many_arguments)]
    fn pool_slots(&mut self, ui: &mut Ui, id: Id, inner: Rect, (columns, rows): (u8, u8), cell: Vec2, first: u32, title: bool, option: u16, kind: PoolKind, actions: &mut Vec<Action>) {
        let tint = self.pool_colour(kind);
        let grid = self.grid();
        let pictures = (cell.x / cell.y - 1.0).abs() < 0.25 || grid.rows as u16 * grid.columns as u16 <= 128;
        let painter = ui.painter().clone();
        let mode = CallMode::of(option);
        let sheet = option & POOL_SHEET != 0;
        let hide_empty = option & POOL_HIDE_EMPTY != 0 && self.function.is_none();
        let scale = font_scale(option);
        // The sheet style is rows about 200 wide and 28 high.
        let ranged = self.range_function();
        let range = self.pool_range.filter(|r| r.0 == id).map(|r| (r.2, r.3)).or(self.range_source.filter(|r| r.0 == kind).map(|r| (r.1, r.2)));
        let (columns, rows) = if sheet {
            (((inner.width() / 200.0).floor() as u8).clamp(1, columns.max(1)), ((inner.height() / 28.0).floor() as u8).max(1))
        } else {
            (columns, rows)
        };
        let visible = columns as u32 * rows as u32;
        for k in 0..visible {
            let size = vec2(inner.width() / columns as f32, inner.height() / rows as f32);
            let slot = Rect::from_min_size(inner.min + vec2((k % columns as u32) as f32 * size.x, (k / columns as u32) as f32 * size.y), size).shrink(2.0);
            let compact = slot.height() < 46.0;
            if title && k == 0 {
                painter.rect_filled(slot, crate::theme::round(4.0), tint);
                painter.text(slot.center(), Align2::CENTER_CENTER, pool_title(kind), FontId::proportional(if compact { 12.0 } else { 14.0 }), ink_for(tint));
                if mode != CallMode::Normal {
                    let at = if compact { slot.right_top() + vec2(-3.0, 2.0) } else { slot.center_bottom() - vec2(0.0, 4.0) };
                    let align = if compact { Align2::RIGHT_TOP } else { Align2::CENTER_BOTTOM };
                    painter.text(at, align, mode.name(), FontId::proportional(10.0), ink_for(tint));
                }
                continue;
            }
            let number = first + k + u32::from(!title);
            if number > POOL_SIZE as u32 {
                continue;
            }
            let number = number as u16;
            let content = self.slot(kind, number);
            if hide_empty && content.is_none() {
                continue;
            }
            let response = ui.interact(slot, id.with(("slot", number)), Sense::click());
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{} {number}", pool_name(kind))));
            let pressed = response.hovered() || response.is_pointer_button_down_on() || self.function_source == Some((kind, number));
            match content {
                Some(content) => {
                    if sheet {
                        let fill = if content.lit { tint.gamma_multiply(0.35) } else if pressed { PANEL3() } else { PANEL2() };
                        painter.rect(slot, crate::theme::round(3.0), fill, Stroke::new(1.0, if content.lit { tint } else if pressed { ACCENT } else { LINE() }), StrokeKind::Inside);
                        let applied = content.applied || content.links.iter().any(|id| self.show.is_selected(*id));
                        if applied {
                            let mark = Rect::from_min_size(slot.left_top() + vec2(3.0, 4.0), vec2(3.0, slot.height() - 8.0));
                            painter.rect_filled(mark, crate::theme::round(1.0), if content.applied { GREEN } else { Color32::from_rgb(255, 214, 60) });
                        }
                        painter.text(slot.left_center() + vec2(10.0, 0.0), Align2::LEFT_CENTER, number.to_string(), FontId::monospace(11.0), DIM());
                        let mut right = slot.right() - 6.0;
                        if let Some(colour) = content.swatch {
                            let swatch = Rect::from_min_max(pos2(right - 22.0, slot.top() + 4.0), pos2(right, slot.bottom() - 4.0));
                            painter.rect(swatch, crate::theme::round(2.0), colour, Stroke::new(1.0, Color32::from_black_alpha(160)), StrokeKind::Inside);
                            right -= 28.0;
                        }
                        let text = Rect::from_min_max(pos2(slot.left() + 44.0, slot.top()), pos2(right, slot.bottom()));
                        painter.with_clip_rect(text).text(text.left_center(), Align2::LEFT_CENTER, &content.name, FontId::proportional(12.0 * scale), TEXT());
                    } else {
                        let existing: Vec<u32> = content.links.iter().copied().filter(|id| self.show.fixture(*id).is_some()).collect();
                        let orphan = !content.links.is_empty() && existing.is_empty();
                        let fill = if content.lit { tint.gamma_multiply(0.35) } else if pressed { PANEL3() } else { PANEL2() };
                        let stroke = if content.lit { Stroke::new(2.0, tint) } else { Stroke::new(1.0, if pressed { ACCENT } else { LINE() }) };
                        painter.rect(slot, crate::theme::round(4.0), if orphan { BG() } else { fill }, stroke, StrokeKind::Inside);
                        if !existing.is_empty() || content.applied {
                            let selected = existing.iter().filter(|id| self.show.is_selected(**id)).count();
                            let status = if content.applied {
                                GREEN
                            } else if selected > 0 {
                                Color32::from_rgb(255, 214, 60)
                            } else {
                                Color32::from_gray(80)
                            };
                            let bar = Rect::from_min_size(slot.min + vec2(4.0, 2.0), vec2(slot.width() - 8.0, 3.0));
                            painter.rect_filled(bar, crate::theme::round(1.0), status);
                        }
                        let dim = if orphan { 0.35 } else { 1.0 };
                        let style = pictures.then(|| self.show.styles.get(&style_key(kind, number))).flatten();
                        if let Some(drawing) = style {
                            draw_style(&painter.with_clip_rect(slot.shrink(2.0)), slot.shrink(2.0), drawing);
                        }
                        // The Icons pool shows its pictures; other places show the icon they were given.
                        let icon = if kind == PoolKind::Icons { Some(number) } else { self.show.icon_links.get(&format!("{}/{number}", super::locks::pool_key(kind))).copied() };
                        let icon_box = Rect::from_min_max(slot.left_top() + vec2(6.0, 14.0), slot.right_bottom() - vec2(6.0, if compact { 4.0 } else { 18.0 }));
                        let mut drew_icon = style.is_none() && icon_box.height() > 8.0 && icon.is_some_and(|n| self.paint_icon(ui, &painter.with_clip_rect(slot.shrink(2.0)), icon_box, n, TEXT().gamma_multiply(dim)));
                        if let Some(image) = content.picture.and_then(|n| self.show.images.get(&n))
                            && icon_box.height() > 8.0
                            && painter.clip_rect().intersects(icon_box)
                        {
                            egui::Image::from_bytes(image.image.uri(), image.image.data.clone()).maintain_aspect_ratio(true).paint_at(ui, icon_box);
                            drew_icon = true;
                        }
                        if let Some(info) = &content.info {
                            let size = if compact { 12.0 } else { 16.0 } * scale;
                            painter.text(slot.center() - vec2(0.0, if compact { 0.0 } else { 3.0 }), Align2::CENTER_CENTER, info, FontId::monospace(size), if content.lit { TEXT() } else { TEXT().gamma_multiply(0.75) });
                        }
                        painter.text(slot.left_top() + vec2(5.0, 6.0), Align2::LEFT_TOP, number.to_string(), FontId::monospace(9.0), DIM());
                        if self.editing.as_ref().is_some_and(|e| e.kind == kind && e.number == number) {
                            painter.text(slot.right_bottom() + vec2(-5.0, -4.0), Align2::RIGHT_BOTTOM, "Edit", FontId::proportional(12.0), crate::theme::RED);
                        }
                        if let Some((scope, active)) = content.badge {
                            let corner = slot.right_top() + vec2(-6.0, 6.0);
                            painter.text(corner, Align2::RIGHT_TOP, scope, FontId::monospace(11.0), TEXT());
                            let mut left = corner + vec2(-14.0, 0.0);
                            if let Some(relative) = content.relative {
                                painter.text(left, Align2::RIGHT_TOP, if relative { "R" } else { "A" }, FontId::monospace(11.0), ACCENT);
                                left += vec2(-12.0, 0.0);
                            }
                            if active > 0 {
                                painter.text(left, Align2::RIGHT_TOP, active.to_string(), FontId::monospace(11.0), Color32::from_rgb(0, 230, 255));
                            }
                        }
                        match content.swatch.map(|c| c.gamma_multiply(dim)) {
                            _ if style.is_some() || drew_icon => {}
                            Some(colour) if !compact => {
                                let swatch = Rect::from_min_max(slot.left_top() + vec2(6.0, 17.0), slot.right_bottom() - vec2(6.0, 22.0));
                                if swatch.height() > 4.0 {
                                    painter.rect(swatch, crate::theme::round(3.0), colour, Stroke::new(1.0, Color32::from_black_alpha(160)), StrokeKind::Inside);
                                }
                            }
                            _ => {}
                        }
                        let name_size = if compact { 11.0 } else { 12.0 } * scale;
                        if option & POOL_NO_LABEL == 0 {
                            painter.text(slot.left_bottom() + vec2(5.0, -4.0), Align2::LEFT_BOTTOM, &content.name, FontId::proportional(name_size), TEXT().gamma_multiply(dim));
                        }
                    }
                }
                None => {
                    let stroke = Stroke::new(1.0, if pressed { ACCENT } else { Color32::from_gray(40) });
                    painter.rect(slot, crate::theme::round(4.0), if pressed { PANEL2() } else { BG() }, stroke, StrokeKind::Inside);
                    painter.text(slot.left_top() + vec2(5.0, 3.0), Align2::LEFT_TOP, number.to_string(), FontId::monospace(9.0), DIM().gamma_multiply(0.6));
                }
            }
            if !self.global_locked() && self.show.locks.contains_key(&format!("{}/{number}", super::locks::pool_key(kind))) {
                super::locks::lock_icon(&painter, slot.right_bottom() + vec2(-9.0, -9.0), 11.0, super::locks::LOCK);
            }
            let target = Target::Slot(kind, number);
            let flash = mode == CallMode::Flash && self.function.is_none();
            if flash && self.pool_flash.is_none() && response.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_down()) {
                self.pool_flash = Some((kind, number));
                actions.push(Action::PoolFlash(kind, number, true));
            }
            if self.pool_flash == Some((kind, number)) && !ui.input(|i| i.pointer.primary_down()) {
                self.pool_flash = None;
                actions.push(Action::PoolFlash(kind, number, false));
            }
            if range.is_some_and(|(a, b)| (a..=b).contains(&number)) {
                painter.rect(slot, crate::theme::round(4.0), ACCENT.gamma_multiply(0.18), Stroke::new(2.5, ACCENT), StrokeKind::Inside);
            }
            if !flash && !ranged && self.long_press(ui, &response, target) {
                self.slot_hold = Some(target);
            }
            if self.slot_hold == Some(target) {
                if ui.input(|i| i.pointer.any_down()) {
                    let moved = ui.input(|i| match (i.pointer.press_origin(), i.pointer.interact_pos()) {
                        (Some(from), Some(to)) => from.distance(to) > 12.0,
                        _ => false,
                    });
                    if moved {
                        self.slot_hold = None;
                        actions.push(Action::SlotMenu(kind, number, slot));
                    }
                } else {
                    self.slot_hold = None;
                    actions.push(Action::SlotHold(kind, number));
                }
            }
            if response.secondary_clicked() {
                actions.push(Action::SlotHold(kind, number));
            }
            if response.clicked() {
                if self.long_pressed {
                    self.long_pressed = false;
                } else if flash {
                } else if response.double_clicked() && mode == CallMode::Normal {
                    actions.push(Action::SlotDouble(kind, number));
                } else {
                    actions.push(Action::PoolTap(kind, number, mode));
                }
            }
        }
        if ranged {
            let size = vec2(inner.width() / columns as f32, inner.height() / rows as f32);
            let at = |pos: egui::Pos2| -> Option<u16> {
                if !inner.contains(pos) {
                    return None;
                }
                let (column, row) = (((pos.x - inner.left()) / size.x) as u32, ((pos.y - inner.top()) / size.y) as u32);
                let k = row * columns as u32 + column.min(columns as u32 - 1);
                if title && k == 0 {
                    return None;
                }
                let number = first + k + u32::from(!title);
                (1..=POOL_SIZE as u32).contains(&number).then_some(number as u16)
            };
            let (origin, pointer, down) = ui.input(|i| (i.pointer.press_origin(), i.pointer.interact_pos(), i.pointer.primary_down()));
            if down
                && let (Some(origin), Some(pointer)) = (origin, pointer)
                && origin.distance(pointer) > 12.0
                && let Some(start) = at(origin)
            {
                let end = at(pointer).or(self.pool_range.filter(|r| r.0 == id).map(|r| if r.2 == start { r.3 } else { r.2 })).unwrap_or(start);
                self.pool_range = Some((id, kind, start.min(end), start.max(end)));
            } else if !down && let Some((_, kind, a, b)) = self.pool_range.filter(|r| r.0 == id) {
                self.pool_range = None;
                actions.push(Action::PoolRange(kind, a, b));
            }
        } else if self.pool_range.is_some_and(|r| r.0 == id) {
            self.pool_range = None;
        }
    }

    pub(super) fn pool_tap(&mut self, kind: PoolKind, number: u16, now: f64) {
        self.pool_call(kind, number, CallMode::Normal, now);
    }

    /// A tap on a pool place, as the call mode of its window says.
    pub(super) fn pool_call(&mut self, kind: PoolKind, number: u16, mode: CallMode, now: f64) {
        if self.function.is_some() {
            self.pool_function(kind, number);
            return;
        }
        let name = format!("{} {number}", pool_name(kind));
        let Some(slot) = self.slot(kind, number) else {
            if kind == PoolKind::Icons {
                self.icon_picker = Some(number);
            } else if matches!(kind, PoolKind::Timers | PoolKind::Agenda | PoolKind::Profiles | PoolKind::Images | PoolKind::Gels | PoolKind::Timecode) {
                self.extra_create(kind, number);
            } else {
                self.message = Ok(format!("{name} is empty: right click or hold to create it"));
            }
            return;
        };
        let links: Vec<u32> = slot.links.iter().copied().filter(|id| self.show.fixture(*id).is_some()).collect();
        if links.is_empty() && !slot.links.is_empty() && matches!(kind, PoolKind::Preset(_) | PoolKind::Groups) {
            self.message = Err(format!("{name} is inactive: its fixtures are gone"));
            return;
        }
        let members = if kind == PoolKind::Groups { self.show.group_members(number as u32) } else { links.clone() };
        match (mode, kind) {
            (CallMode::Select, PoolKind::Preset(_) | PoolKind::Groups | PoolKind::Effects | PoolKind::Sequences) => {
                let count = self.show.select(&members);
                self.message = Ok(format!("{name} \"{}\": {count} selected", slot.name));
            }
            (CallMode::Select, PoolKind::Actions) => self.message = Ok(format!("{name}: this window is in Select mode, it does not run")),
            (CallMode::Toggle, PoolKind::Preset(attribute)) if self.show.preset_count(attribute, number) > 0 => {
                let count = self.show.unapply(attribute, number);
                self.message = Ok(format!("{name} \"{}\" off: {count} fixtures", slot.name));
            }
            (CallMode::Toggle | CallMode::FastCall, PoolKind::Preset(attribute)) => self.preset_fire(attribute, number, &links),
            (_, PoolKind::Preset(attribute)) => {
                if self.show.selection.is_empty() && !links.is_empty() {
                    let count = self.show.select(&links);
                    self.message = Ok(format!("{name} \"{}\": {count} selected. Tap again to apply", slot.name));
                } else {
                    self.preset_fire(attribute, number, &links);
                }
            }
            (CallMode::Toggle, PoolKind::Groups) if !members.is_empty() && members.iter().all(|id| self.show.is_selected(*id)) => {
                let ids: Vec<u32> = self.show.selection.iter().copied().filter(|id| !members.contains(id)).collect();
                let count = self.show.select(&ids);
                self.message = Ok(format!("{name} out: {count} selected"));
            }
            (_, PoolKind::Groups) => {
                let sign = if matches!(mode, CallMode::Toggle | CallMode::Additive) { 1 } else { self.take_modifier() };
                let mut ids = if sign == 0 { Vec::new() } else { self.show.selection.clone() };
                if sign < 0 {
                    ids.retain(|id| !members.contains(id));
                } else {
                    for id in &members {
                        if !ids.contains(id) {
                            ids.push(*id);
                        }
                    }
                }
                let count = self.show.select(&ids);
                let verb = match sign {
                    1 => "added",
                    -1 => "taken out",
                    _ => "selected",
                };
                self.message = Ok(format!("{name} {verb}: {count} selected"));
            }
            (CallMode::Toggle, PoolKind::Effects) if self.show.effect(number as u32).is_some_and(|e| e.running()) => {
                self.show.stop_effect(number as u32, now);
                self.message = Ok(format!("{} off", slot.name));
            }
            (CallMode::Toggle | CallMode::FastCall, PoolKind::Effects) => self.effect_fire(number as u32, now),
            (_, PoolKind::Effects) => self.effect_tap(number as u32, now),
            (_, PoolKind::Views) => {
                self.camera = self.show.views[&number].camera;
                self.current_view = Some(number);
                self.stage_edit = false;
                self.message = Ok(format!("{name} on the stage view"));
            }
            (_, PoolKind::Stages) => {
                self.checkpoint();
                let count = self.show.recall_stage(number);
                self.message = Ok(format!("{name} on the stage view: {count} fixtures"));
            }
            (_, PoolKind::Pages) => self.go_page(number),
            (_, PoolKind::Filters) => {
                let on = self.show.active_filter != Some(number);
                self.show.active_filter = on.then_some(number);
                self.message = Ok(if on { format!("{name} \"{}\" on: Store and presets only use its attributes", slot.name) } else { format!("{name} off: every attribute") });
            }
            (_, PoolKind::Worlds) => {
                let on = self.show.active_world != Some(number);
                self.show.active_world = on.then_some(number);
                if on {
                    let ids: Vec<u32> = self.show.selection.iter().copied().filter(|id| self.show.in_world(*id)).collect();
                    self.show.select(&ids);
                }
                self.message = Ok(if on { format!("{name} \"{}\" on: only its fixtures can be selected", slot.name) } else { format!("{name} off: every fixture") });
            }
            (_, PoolKind::Tricks) => {
                let on = self.show.active_trick != Some(number);
                self.show.active_trick = on.then_some(number);
                let trick = self.show.trick();
                if on && trick.interleave > 1 {
                    let ids: Vec<u32> = self.show.selection.iter().enumerate().filter(|(i, _)| trick.keeps(*i)).map(|(_, id)| *id).collect();
                    self.show.select(&ids);
                }
                self.message = Ok(if on { format!("{name} \"{}\" on: effects started now spread with it", slot.name) } else { format!("{name} off") });
            }
            (_, PoolKind::Actions) => self.run_action_macro(number),
            (_, PoolKind::Icons) => self.icon_picker = Some(number),
            (_, PoolKind::Timers | PoolKind::Agenda | PoolKind::Profiles | PoolKind::Images | PoolKind::Gels | PoolKind::Timecode) => self.extra_call(kind, number, now),
            (_, PoolKind::Sequences) => {
                let sequence = &self.show.sequences[&(number as u32)];
                self.message = Ok(format!("{} has {} cues. Use Assign to put it on an executor.", sequence.name, sequence.cues.len()));
            }
        }
    }

    /// Press and release of a pool place in Flash mode.
    pub(super) fn pool_flash(&mut self, kind: PoolKind, number: u16, on: bool, now: f64) {
        match kind {
            PoolKind::Preset(attribute) if on => {
                let links: Vec<u32> = self.slot(kind, number).map(|s| s.links).unwrap_or_default().into_iter().filter(|id| self.show.fixture(*id).is_some()).collect();
                self.preset_fire(attribute, number, &links);
            }
            PoolKind::Preset(attribute) => {
                self.show.unapply(attribute, number);
            }
            PoolKind::Effects if on => self.effect_fire(number as u32, now),
            PoolKind::Effects => self.show.stop_effect(number as u32, now),
            _ if on => self.pool_call(kind, number, CallMode::Normal, now),
            _ => {}
        }
    }

    /// Applies a preset to the selection, or to its own fixtures when none are selected.
    fn preset_fire(&mut self, attribute: Attribute, number: u16, links: &[u32]) {
        if self.show.selection.is_empty() && !links.is_empty() {
            self.show.select(links);
        }
        let name = format!("{} {number}", pool_name(PoolKind::Preset(attribute)));
        let preset = self.show.pool(attribute).presets.get(&number).map(|p| p.name.clone()).unwrap_or_default();
        let changed = self.show.apply(attribute, number).unwrap_or(0);
        self.message = if changed > 0 {
            Ok(format!("{name} \"{preset}\" → {changed} fixtures"))
        } else {
            Err(format!("Select fixtures before using {name}"))
        };
    }

    /// Runs an effect on the selection, or on its own fixtures when none are selected.
    fn effect_fire(&mut self, id: u32, now: f64) {
        let Some(effect) = self.show.effect(id) else { return };
        let name = effect.name.clone();
        // Only a selective effect has fixtures of its own; a universal one runs on the selection.
        let stored: Vec<u32> = if effect.scope == crate::effects::Scope::Selective { effect.fixtures.iter().copied().filter(|f| self.show.fixture(*f).is_some()).collect() } else { Vec::new() };
        let targets = if !self.show.selection.is_empty() { self.show.selection.clone() } else { stored };
        if targets.is_empty() {
            self.message = Err(format!("Select fixtures to run {name}"));
            return;
        }
        self.message = self.show.start_effect_on(id, targets, now).map(|count| format!("{name} running on {count} fixtures"));
    }

    /// A tap on one fixture in a sheet or a view: it alone is selected and the others are let go (their values stay
    /// in the programmer). With Ctrl, or + before it, it is added (Ctrl takes it out if it was in); - takes it out.
    pub(super) fn tap_fixture(&mut self, id: u32, ctrl: bool) {
        let sign = if ctrl { 2 } else { self.take_modifier() };
        let mut ids = self.show.selection.clone();
        match sign {
            0 => ids = vec![id],
            1 => {
                if !ids.contains(&id) {
                    ids.push(id);
                }
            }
            -1 => ids.retain(|i| *i != id),
            _ => {
                if ids.contains(&id) {
                    ids.retain(|i| *i != id);
                } else {
                    ids.push(id);
                }
            }
        }
        self.show.select(&ids);
        if sign >= 0 && !self.show.in_world(id) {
            self.message = Err(format!("Fixture {id} is outside the active World"));
        }
    }

    /// The attributes a Filter lets through.
    pub(super) fn filter_editor_dialog(&mut self, ctx: &egui::Context) {
        let Some(number) = self.filter_editor else { return };
        let Some(mut filter) = self.show.filters.get(&number).cloned() else {
            self.filter_editor = None;
            return;
        };
        let before = filter.clone();
        let mut close = false;
        let modal = egui::Modal::new(Id::unique("filter-editor")).show(ctx, |ui| {
            ui.set_width(560.0);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(format!("Filter {number}  {}", filter.name)).size(18.0).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| close = super::close_x(ui));
            });
            ui.label(egui::RichText::new("While this Filter is on, Store keeps only these attributes and presets only apply them.").color(DIM()));
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                for attribute in Attribute::ALL.into_iter().skip(1) {
                    let on = filter.attributes.contains(&attribute);
                    let response = super::option_button(ui, on, attribute.name(), vec2(100.0, 44.0));
                    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, format!("Filter {}", attribute.name())));
                    if response.clicked() {
                        if on {
                            filter.attributes.retain(|a| *a != attribute);
                        } else {
                            filter.attributes.push(attribute);
                            filter.attributes.sort();
                        }
                    }
                }
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.add(egui::Button::new(egui::RichText::new("All").size(15.0)).min_size(vec2(100.0, 40.0))).clicked() {
                    filter.attributes = Attribute::ALL.into_iter().skip(1).collect();
                }
                if ui.add(egui::Button::new(egui::RichText::new("None").size(15.0)).min_size(vec2(100.0, 40.0))).clicked() {
                    filter.attributes.clear();
                }
            });
        });
        if filter != before {
            self.show.filters.insert(number, filter);
        }
        if close || modal.should_close() {
            self.filter_editor = None;
        }
    }

    /// Interleave, Blocks, Groups and Wings of an LJTrick.
    pub(super) fn trick_editor_dialog(&mut self, ctx: &egui::Context) {
        let Some(number) = self.trick_editor else { return };
        let Some(mut trick) = self.show.tricks.get(&number).cloned() else {
            self.trick_editor = None;
            return;
        };
        let before = trick.clone();
        let mut close = false;
        let modal = egui::Modal::new(Id::unique("trick-editor")).show(ctx, |ui| {
            ui.set_width(600.0);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(format!("LJTrick {number}  {}", trick.name)).size(18.0).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| close = super::close_x(ui));
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                let t = &mut trick.trick;
                for (name, value) in [("Interleave", &mut t.interleave), ("Offset", &mut t.offset), ("Blocks", &mut t.blocks), ("Groups", &mut t.groups), ("Wings", &mut t.wings)] {
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new(name.to_uppercase()).monospace().color(DIM()));
                        let response = ui.add_sized(vec2(90.0, 40.0), egui::DragValue::new(value).range(0..=64).speed(0.1));
                        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, name));
                    });
                }
            });
            ui.add_space(8.0);
            ui.label(egui::RichText::new("Interleave keeps one fixture of every so many when the LJTrick is turned on (Offset says which, from 1). Blocks: so many fixtures in a row take the same phase. Groups: the phase repeats every so many fixtures. Wings: the fixtures split in so many wings, every other one mirrored. They act on the effects started while the LJTrick is on.").size(12.0).color(DIM()));
        });
        if trick != before {
            self.show.tricks.insert(number, trick);
        }
        if close || modal.should_close() {
            self.trick_editor = None;
        }
    }

    /// A + or - at the end of the command line (or the + / - key held) adds or takes out the next group.
    pub(super) fn take_modifier(&mut self) -> i8 {
        let line = self.line.trim_end();
        let sign = if line.ends_with('+') {
            1
        } else if line.ends_with('-') {
            -1
        } else {
            0
        };
        if sign != 0 {
            self.line = line[..line.len() - 1].trim_end().to_string();
            return sign;
        }
        self.pool_held
    }

    pub(super) fn slot_hold(&mut self, kind: PoolKind, number: u16) {
        self.slot_edit(kind, number);
    }

    pub(super) fn slot_double(&mut self, kind: PoolKind, number: u16) {
        if kind == PoolKind::Groups && self.slot(kind, number).is_some() {
            let count = self.show.select(&self.show.group_members(number as u32));
            self.message = Ok(format!("Only Group {number}: {count} selected"));
        } else {
            self.pool_tap(kind, number, self.now);
        }
    }

    pub(super) fn slot_menu(&mut self, kind: PoolKind, number: u16, anchor: Rect) {
        if self.slot(kind, number).is_none() {
            return;
        }
        if kind == PoolKind::Effects {
            self.open_effects(true);
            self.open_effect(number as u32);
        } else {
            self.menu = Some(Menu { target: Target::Slot(kind, number), anchor });
        }
    }

    pub(super) fn slot_menu_action(&mut self, kind: PoolKind, number: u16, action: &str) {
        let function = match action {
            "Label" => Function::Label,
            "Style" => Function::Style,
            "Delete style" => Function::DeleteStyle,
            _ => Function::Delete,
        };
        self.function = Some(function);
        self.function_source = None;
        self.pool_function(kind, number);
    }

    fn store_preset(&mut self, attribute: Attribute, number: u16) -> bool {
        if self.show.selection.is_empty() && !self.show.universal.is_empty() {
            let values = self.show.universal.clone();
            let stored = self.show.store_universal(attribute, number, &values);
            self.message = if stored {
                Ok(format!("Stored {} {number} as universal", attribute.name()))
            } else {
                Err(format!("The programmer has no {} values to store", attribute.name()))
            };
            return stored;
        }
        let stored = self.show.store(attribute, number);
        self.message = if stored { Ok(format!("Stored {} {number}", attribute.name())) } else { Err("Select fixtures, then store".into()) };
        stored
    }

    /// Store on a View or Stage View that has fixtures, with fixtures selected.
    pub(super) fn layout_store_dialog(&mut self, ctx: &egui::Context) {
        let Some((kind, number)) = self.layout_store else { return };
        let name = format!("{} {number}", pool_name(kind));
        let mut choice = None;
        let modal = egui::Modal::new(Id::unique("layout-store")).show(ctx, |ui| {
            ui.set_width(460.0);
            ui.label(egui::RichText::new(format!("{name} already exists")).size(18.0).strong());
            ui.label(egui::RichText::new(format!("Merge adds the {} selected fixtures to it; Overwrite keeps only them; Remove takes them out.", self.show.selection.len())).color(DIM()));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                for (text, value) in [("Merge", Some(0)), ("Overwrite", Some(1)), ("Remove", Some(2)), ("Cancel", None)] {
                    let button = egui::Button::new(egui::RichText::new(text).size(16.0)).min_size(vec2(110.0, 50.0));
                    let button = if text == "Overwrite" || text == "Remove" { button.fill(crate::theme::RED) } else { button };
                    if ui.add(button).clicked() {
                        choice = Some(value);
                    }
                }
            });
        });
        let choice = choice.or(modal.should_close().then_some(None));
        let Some(choice) = choice else { return };
        self.layout_store = None;
        let Some(choice) = choice else {
            self.message = Ok(format!("{name} left as it was"));
            return;
        };
        self.checkpoint();
        let ids = self.show.selection.clone();
        if choice == 2 {
            let removed = if kind == PoolKind::Views {
                self.show.views.get_mut(&number).map_or(0, |v| ids.iter().filter(|id| v.fixtures.remove(id).is_some()).count())
            } else {
                self.show.stages.get_mut(&number).map_or(0, |s| ids.iter().filter(|id| s.places.remove(id).is_some()).count())
            };
            self.message = Ok(format!("{removed} fixtures taken out of {name}"));
            return;
        }
        let merge = choice == 0;
        let count = if kind == PoolKind::Views {
            if let Some(view) = self.show.views.get_mut(&number) {
                view.camera = self.camera;
            }
            self.current_view = Some(number);
            if merge { self.show.assign_view(&ids, number); self.show.views[&number].fixtures.len() } else { self.show.overwrite_view(&ids, number) }
        } else {
            self.show.store_stage_of(number, &ids, merge);
            self.show.recall_stage(number)
        };
        self.message = Ok(format!("{name} {}: {count} fixtures", if merge { "merged" } else { "overwritten" }));
    }

    pub(super) fn store_view(&mut self, number: u16) {
        let new = !self.show.views.contains_key(&number);
        self.show.store_view(number, self.camera);
        self.current_view = Some(number);
        let count = self.show.views[&number].fixtures.len();
        self.message = Ok(if new { format!("Stored View {number} with {count} fixtures") } else { format!("View {number} camera updated: use Assign Fixture … View {number} to add fixtures") });
    }

    pub(super) fn store_effect_into(&mut self, slot: u32) -> bool {
        let Some(from) = self.effect_edit else {
            self.message = Err("Open an effect in Effects before storing it".into());
            return false;
        };
        if from != slot && self.show.effect(slot).is_some() {
            self.effect_store_choice = Some(slot);
            return false;
        }
        self.store_effect_as(from, slot, false)
    }

    fn store_effect_as(&mut self, from: u32, slot: u32, merge: bool) -> bool {
        self.checkpoint();
        let stored = if merge { self.show.merge_effect(from, slot) } else { self.show.store_effect(from, slot) };
        if stored {
            self.effect_edit = Some(slot);
            self.effect_original = self.show.effect(slot).cloned();
            self.effect_slot = None;
            self.message = Ok(format!("{} Effect {slot}", if merge { "Merged into" } else { "Stored" }));
        }
        stored
    }

    pub(super) fn effect_overwrite_dialog(&mut self, ctx: &egui::Context) {
        let Some(slot) = self.effect_store_choice else { return };
        let mut choice = None;
        let modal = egui::Modal::new(Id::unique("effect-store-choice")).show(ctx, |ui| {
            ui.set_width(420.0);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(format!("Effect {slot} already exists")).size(18.0).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if super::close_x(ui) {
                        choice = Some("Cancel");
                    }
                });
            });
            ui.label(egui::RichText::new("Overwrite replaces it, Merge adds the new layers and fixtures to it.").color(DIM()));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                for option in ["Overwrite", "Merge", "Cancel"] {
                    let fill = if option == "Cancel" { PANEL2() } else { crate::theme::RED };
                    if ui.add(egui::Button::new(egui::RichText::new(option).size(16.0).color(TEXT())).fill(fill).min_size(vec2(126.0, 52.0))).clicked() {
                        choice = Some(option);
                    }
                }
            });
        });
        let Some(choice) = choice.or(modal.should_close().then_some("Cancel")) else { return };
        self.effect_store_choice = None;
        self.function = None;
        let Some(from) = self.effect_edit else { return };
        match choice {
            "Overwrite" => {
                self.store_effect_as(from, slot, false);
            }
            "Merge" => {
                self.store_effect_as(from, slot, true);
            }
            _ => self.message = Ok("Store cancelled".into()),
        }
    }

    pub(super) fn effect_tap(&mut self, id: u32, now: f64) {
        let Some(effect) = self.show.effect(id) else { return };
        let name = effect.name.clone();
        if effect.running() {
            self.message = Ok(format!("{name} is running: use Off to stop it"));
            return;
        }
        let targets = if effect.scope == crate::effects::Scope::Selective {
            let fixtures: Vec<u32> = effect.fixtures.iter().copied().filter(|f| self.show.fixture(*f).is_some()).collect();
            if self.show.selection.is_empty() || self.show.selection.iter().any(|f| !fixtures.contains(f)) {
                let count = self.show.select(&fixtures);
                self.message = Ok(format!("{name}: {count} fixtures selected. Tap again to run it"));
                return;
            }
            self.show.selection.clone()
        } else {
            if self.show.selection.is_empty() {
                self.message = Err(format!("Select fixtures to run {name}"));
                return;
            }
            self.show.selection.clone()
        };
        self.message = self.show.start_effect_on(id, targets, now).map(|count| format!("{name} running on {count} fixtures"));
    }

    /// Copies (or moves, swapping with what was there) one pool place to another.
    fn pool_copy(&mut self, kind: PoolKind, from: u16, number: u16, moving: bool) -> bool {
        match kind {
            PoolKind::Preset(attribute) if moving => self.show.move_preset(attribute, from, number),
            PoolKind::Preset(attribute) => self.show.copy_preset(attribute, from, number),
            PoolKind::Effects if moving => self.show.move_effect(from as u32, number as u32),
            PoolKind::Effects => self.show.copy_effect(from as u32, number as u32),
            PoolKind::Pages => {
                self.copy_page(from, number, moving);
                true
            }
            PoolKind::Groups => {
                let (from, to) = (from as u32, number as u32);
                let group = self.show.pool_groups[&from].clone();
                let previous = self.show.pool_groups.insert(to, group);
                if moving {
                    match previous {
                        Some(previous) => self.show.pool_groups.insert(from, previous),
                        None => self.show.pool_groups.remove(&from),
                    };
                }
                true
            }
            PoolKind::Actions => {
                let action = self.show.actions[&from].clone();
                let previous = self.show.actions.insert(number, action);
                if moving {
                    match previous {
                        Some(previous) => self.show.actions.insert(from, previous),
                        None => self.show.actions.remove(&from),
                    };
                }
                true
            }
            PoolKind::Filters => swap_in(&mut self.show.filters, from, number, moving),
            PoolKind::Worlds => swap_in(&mut self.show.worlds, from, number, moving),
            PoolKind::Tricks => swap_in(&mut self.show.tricks, from, number, moving),
            PoolKind::Timers => swap_in(&mut self.show.timers, from, number, moving),
            PoolKind::Agenda => swap_in(&mut self.show.agenda, from, number, moving),
            PoolKind::Profiles => {
                let done = swap_in(&mut self.show.profiles, from, number, moving);
                if moving {
                    for link in self.show.profile_links.values_mut() {
                        if *link == from {
                            *link = number;
                        } else if *link == number {
                            *link = from;
                        }
                    }
                }
                done
            }
            PoolKind::Images => {
                let done = swap_in(&mut self.show.images, from, number, moving);
                if moving {
                    for view in self.show.views.values_mut() {
                        if view.options.background_image == from {
                            view.options.background_image = number;
                        } else if view.options.background_image == number {
                            view.options.background_image = from;
                        }
                    }
                }
                done
            }
            PoolKind::Gels => swap_in(&mut self.show.gels, from, number, moving),
            PoolKind::Timecode => {
                if moving && matches!(self.tc.show, Some(n) if n == from || n == number) {
                    self.tc = Default::default();
                }
                swap_in(&mut self.show.timecodes, from, number, moving)
            }
            PoolKind::Icons => {
                let icon = self.show.icons[&from].clone();
                let previous = self.show.icons.insert(number, icon);
                if moving {
                    match previous {
                        Some(previous) => self.show.icons.insert(from, previous),
                        None => self.show.icons.remove(&from),
                    };
                    for link in self.show.icon_links.values_mut() {
                        if *link == from {
                            *link = number;
                        } else if *link == number {
                            *link = from;
                        }
                    }
                }
                true
            }
            PoolKind::Stages => {
                let stage = self.show.stages[&from].clone();
                let previous = self.show.stages.insert(number, stage);
                if moving {
                    match previous {
                        Some(previous) => self.show.stages.insert(from, previous),
                        None => self.show.stages.remove(&from),
                    };
                }
                true
            }
            PoolKind::Views => {
                let view = self.show.views.remove(&from).unwrap();
                if let Some(previous) = self.show.views.insert(number, view.clone())
                    && moving
                {
                    self.show.views.insert(from, previous);
                }
                if !moving {
                    self.show.views.insert(from, view);
                }
                true
            }
            _ => false,
        }
    }

    /// Empties one pool place and frees the executors that played it.
    fn pool_delete(&mut self, kind: PoolKind, number: u16) -> Result<(), String> {
        match kind {
            PoolKind::Preset(attribute) => {
                self.show.delete_preset(attribute, number);
            }
            PoolKind::Effects => {
                self.show.remove_effect(number as u32);
                if self.effect_edit == Some(number as u32) {
                    self.effect_edit = None;
                }
            }
            PoolKind::Views => {
                self.show.views.remove(&number);
            }
            PoolKind::Stages => {
                self.show.stages.remove(&number);
            }
            PoolKind::Sequences => {
                self.show.sequences.remove(&(number as u32));
            }
            PoolKind::Actions => {
                self.show.actions.remove(&number);
            }
            PoolKind::Filters => {
                self.show.filters.remove(&number);
                if self.show.active_filter == Some(number) {
                    self.show.active_filter = None;
                }
            }
            PoolKind::Worlds => {
                self.show.worlds.remove(&number);
                if self.show.active_world == Some(number) {
                    self.show.active_world = None;
                }
            }
            PoolKind::Tricks => {
                self.show.tricks.remove(&number);
                if self.show.active_trick == Some(number) {
                    self.show.active_trick = None;
                }
            }
            PoolKind::Timers => {
                self.show.timers.remove(&number);
            }
            PoolKind::Agenda => {
                self.show.agenda.remove(&number);
            }
            PoolKind::Profiles => {
                self.show.profiles.remove(&number);
                self.show.profile_links.retain(|_, n| *n != number);
            }
            PoolKind::Images => {
                self.show.images.remove(&number);
                for view in self.show.views.values_mut() {
                    if view.options.background_image == number {
                        view.options.background_image = 0;
                    }
                }
            }
            PoolKind::Gels => {
                self.show.gels.remove(&number);
            }
            PoolKind::Timecode => {
                self.show.timecodes.remove(&number);
                if self.tc.show == Some(number) {
                    self.tc = Default::default();
                }
            }
            PoolKind::Icons => {
                self.show.icons.remove(&number);
                self.show.icon_links.retain(|_, n| *n != number);
            }
            PoolKind::Groups => {
                self.show.pool_groups.remove(&(number as u32));
            }
            PoolKind::Pages => {
                self.remove_page(number)?;
            }
        }
        self.show.styles.remove(&style_key(kind, number));
        self.free_executors(kind, number);
        Ok(())
    }

    /// Move, Copy, Delete and Assign take a range swiped across a pool.
    pub(super) fn range_function(&self) -> bool {
        matches!(self.function, Some(Function::Move | Function::Copy | Function::Delete | Function::Assign)) && self.function_source.is_none()
    }

    /// A range swiped across a pool while Move, Copy, Delete or Assign waits.
    pub(super) fn pool_range(&mut self, kind: PoolKind, first: u16, last: u16) {
        let Some(function) = self.function else { return };
        let numbers: Vec<u16> = (first..=last).filter(|n| self.slot(kind, *n).is_some()).collect();
        let what = format!("{} {first} Thru {last}", pool_name(kind));
        if numbers.is_empty() {
            self.message = Err(format!("{what} are empty"));
            return;
        }
        if let Some(number) = numbers.iter().find(|n| self.slot_locked(kind, **n)) {
            self.message = Err(format!("{} {number} is locked", pool_name(kind)));
            return;
        }
        match function {
            Function::Delete if self.delete_direct => {
                self.checkpoint();
                self.delete_all(kind, &numbers);
                self.function = None;
                self.delete_direct = false;
            }
            Function::Delete => {
                self.delete_confirm = Some((kind, numbers));
                self.function = None;
            }
            Function::Move | Function::Copy => {
                self.range_source = Some((kind, first, last));
                self.function_source = Some((kind, first));
                self.message = Ok(format!("{} {what}: now tap where the first goes", function.name()));
            }
            Function::Assign => {
                self.layout_assign = numbers.iter().map(|n| (kind, *n)).collect();
                self.function_source = Some((kind, numbers[0]));
                self.message = Ok(format!("Assign {what}: tap a 2D view to place them"));
            }
            _ => {}
        }
    }

    fn delete_all(&mut self, kind: PoolKind, numbers: &[u16]) {
        let mut deleted = 0;
        for number in numbers {
            match self.pool_delete(kind, *number) {
                Ok(()) => deleted += 1,
                Err(error) => self.message = Err(error),
            }
        }
        if deleted > 0 {
            self.message = Ok(if numbers.len() == 1 { format!("{} {} deleted", pool_name(kind), numbers[0]) } else { format!("{deleted} {}s deleted", pool_name(kind)) });
        }
        if self.line.starts_with("Delete") {
            self.line.clear();
        }
    }

    /// Delete pressed once asks before it deletes.
    pub(super) fn delete_confirm_dialog(&mut self, ctx: &egui::Context) {
        let Some((kind, numbers)) = self.delete_confirm.clone() else { return };
        let what = match numbers.as_slice() {
            [one] => format!("{} {one}", pool_name(kind)),
            many => format!("{} {}s ({} to {})", many.len(), pool_name(kind), many[0], many[many.len() - 1]),
        };
        let mut choice = None;
        let modal = egui::Modal::new(Id::unique("pool-delete")).show(ctx, |ui| {
            ui.set_width(440.0);
            ui.label(egui::RichText::new(format!("Delete {what}?")).size(18.0).strong());
            ui.label(egui::RichText::new("Press Delete twice to delete without this question.").color(DIM()));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.add(egui::Button::new(egui::RichText::new("Delete").size(16.0).color(TEXT())).fill(crate::theme::RED).min_size(vec2(130.0, 50.0))).clicked() {
                    choice = Some(true);
                }
                if ui.add(egui::Button::new(egui::RichText::new("Cancel").size(16.0)).min_size(vec2(130.0, 50.0))).clicked() {
                    choice = Some(false);
                }
            });
        });
        let Some(delete) = choice.or(modal.should_close().then_some(false)) else { return };
        self.delete_confirm = None;
        if delete {
            self.checkpoint();
            self.delete_all(kind, &numbers);
        } else {
            self.message = Ok(format!("{what} kept"));
            if self.line.starts_with("Delete") {
                self.line.clear();
            }
        }
    }

    /// Store on a preset or group that exists: Merge, Overwrite or Remove the selected fixtures.
    pub(super) fn pool_store_dialog(&mut self, ctx: &egui::Context) {
        let Some((kind, number)) = self.pool_store_choice else { return };
        let name = format!("{} {number}", pool_name(kind));
        let mut choice = None;
        let modal = egui::Modal::new(Id::unique("pool-store")).show(ctx, |ui| {
            ui.set_width(560.0);
            ui.label(egui::RichText::new(format!("{name} already exists")).size(18.0).strong());
            ui.label(egui::RichText::new("Merge adds the selected fixtures and their values to it, Overwrite keeps only them, Remove takes the selected fixtures out of it.").color(DIM()));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                for (text, value) in [("Merge", Some(0)), ("Overwrite", Some(1)), ("Remove", Some(2)), ("Cancel", None)] {
                    let button = egui::Button::new(egui::RichText::new(text).size(16.0).color(TEXT())).min_size(vec2(124.0, 50.0));
                    let button = if text == "Overwrite" || text == "Remove" { button.fill(crate::theme::RED) } else { button };
                    if ui.add(button).clicked() {
                        choice = Some(value);
                    }
                }
            });
        });
        let Some(choice) = choice.or(modal.should_close().then_some(None)) else { return };
        self.pool_store_choice = None;
        if self.line.starts_with("Store") {
            self.line.clear();
        }
        let Some(choice) = choice else {
            self.message = Ok(format!("{name} left as it was"));
            return;
        };
        self.checkpoint();
        let ids = self.show.selection.clone();
        self.message = match (kind, choice) {
            (PoolKind::Preset(attribute), 0) => {
                if self.show.merge_preset(attribute, number) { Ok(format!("Merged into {name}")) } else { Err("Nothing to merge: select fixtures with values".into()) }
            }
            (PoolKind::Preset(attribute), 1) => {
                if self.store_preset(attribute, number) { Ok(format!("{name} overwritten")) } else { self.message.clone() }
            }
            (PoolKind::Preset(attribute), _) => {
                let removed = self.show.remove_from_preset(attribute, number, &ids);
                Ok(format!("{removed} fixtures taken out of {name}"))
            }
            (PoolKind::Worlds, _) => {
                let mut fixtures = self.show.worlds.get(&number).map(|w| w.fixtures.clone()).unwrap_or_default();
                match choice {
                    0 => {
                        for id in &ids {
                            if !fixtures.contains(id) {
                                fixtures.push(*id);
                            }
                        }
                    }
                    1 => fixtures = ids.clone(),
                    _ => fixtures.retain(|id| !ids.contains(id)),
                }
                let count = fixtures.len();
                if let Some(world) = self.show.worlds.get_mut(&number) {
                    world.fixtures = fixtures;
                }
                Ok(format!("{name}: {count} fixtures"))
            }
            (PoolKind::Groups, _) => {
                let group = number as u32;
                let mut fixtures = self.show.pool_groups.get(&group).map(|g| g.fixtures.clone()).unwrap_or_default();
                match choice {
                    0 => fixtures.extend(ids.iter().copied().filter(|id| !self.show.pool_groups[&group].fixtures.contains(id))),
                    1 => fixtures = ids.clone(),
                    _ => fixtures.retain(|id| !ids.contains(id)),
                }
                let count = fixtures.len();
                if count == 0 {
                    self.show.pool_groups.remove(&group);
                    Ok(format!("{name} is empty now: deleted"))
                } else {
                    self.show.store_group(group, fixtures);
                    Ok(format!("{name} {}: {count} fixtures", ["merged", "overwritten", "updated"][choice.min(2)]))
                }
            }
            _ => Ok(String::new()),
        };
    }

    pub(super) fn pool_function(&mut self, kind: PoolKind, number: u16) {
        let Some(function) = self.function else { return };
        let name = format!("{} {number}", pool_name(kind));
        if self.lock_function().is_some() {
            self.lock_tap(vec![format!("{}/{number}", super::locks::pool_key(kind))]);
            return;
        }
        if matches!(function, Function::Store | Function::Update | Function::Delete | Function::Label | Function::Style | Function::DeleteStyle | Function::Move | Function::Copy) && self.refuse(self.slot_locked(kind, number), name.clone()) {
            self.function = None;
            self.function_source = None;
            return;
        }
        let exists = self.slot(kind, number).is_some();
        if matches!(function, Function::Store | Function::Update | Function::Label | Function::Style | Function::DeleteStyle)
            || (matches!(function, Function::Move | Function::Copy) && self.function_source.is_some())
        {
            self.checkpoint();
        }
        let done = match (function, kind) {
            (Function::Lock | Function::Unlock | Function::LockPass, _) => false,
            (Function::On | Function::Off, PoolKind::Effects) if exists => {
                let id = number as u32;
                let now = self.now;
                if function == Function::Off {
                    self.show.stop_effect(id, now);
                    self.message = Ok(format!("{name} off"));
                } else if !self.show.effect(id).is_some_and(|e| e.running()) {
                    self.effect_tap(id, now);
                }
                true
            }
            (Function::On | Function::Off, _) => {
                self.message = Err(format!("{} works on effects and executors", function.name()));
                false
            }
            (Function::Style, _) if exists => {
                self.style_editor = Some(super::history::StyleTarget::Slot(kind, number));
                true
            }
            (Function::DeleteStyle, _) => {
                let removed = self.show.styles.remove(&style_key(kind, number)).is_some();
                self.message = if removed { Ok(format!("Style removed from {name}")) } else { Err(format!("{name} has no style")) };
                removed
            }
            (Function::Assign, PoolKind::Views | PoolKind::Stages) if exists && !self.show.selection.is_empty() => {
                let ids = self.show.selection.clone();
                let added = if kind == PoolKind::Views {
                    self.show.assign_view(&ids, number)
                } else {
                    self.show.store_stage_of(number, &ids, true);
                    ids.len()
                };
                self.message = Ok(format!("{added} fixtures added to {name}"));
                true
            }
            (Function::Assign, PoolKind::Icons) if exists => {
                self.function_source = Some((kind, number));
                self.line = format!("Assign Icon {number} ");
                self.focus_line = true;
                self.message = Ok(format!("Assign {name}: tap a group, preset, effect… or type Fixture 1 Thru 4 and Enter"));
                false
            }
            (Function::Assign, _) if exists && matches!(self.function_source, Some((PoolKind::Icons, _))) => {
                let Some((_, icon)) = self.function_source else { unreachable!() };
                let key = format!("{}/{number}", super::locks::pool_key(kind));
                self.message = self.link_icon(icon, &[key]);
                self.line.clear();
                true
            }
            (Function::Assign, _) if exists => {
                self.function_source = Some((kind, number));
                self.message = Ok(format!("Assign {name}: now tap the executor, or a 2D view to place it there"));
                false
            }
            (Function::Assign | Function::Edit, _) => {
                self.message = Err(format!("{} works with executors: tap a pool item, then the executor", function.name()));
                false
            }
            (Function::Store, PoolKind::Preset(_)) if exists && (!self.show.selection.is_empty() || !self.show.universal.is_empty()) => {
                self.pool_store_choice = Some((kind, number));
                true
            }
            (Function::Store, PoolKind::Preset(attribute)) => self.store_preset(attribute, number),
            (Function::Store, PoolKind::Groups) if exists && !self.show.selection.is_empty() => {
                self.pool_store_choice = Some((kind, number));
                true
            }
            (Function::Update, PoolKind::Preset(attribute)) if exists => {
                let count = self.show.update_preset(attribute, number);
                self.message = if count > 0 { Ok(format!("{name} updated: {count} fixtures")) } else { Err(format!("The programmer has no {} values for the fixtures of {name}", attribute.name())) };
                count > 0
            }
            (Function::Update, _) => {
                self.message = Err("Update: tap a preset to update it with the programmer values".into());
                false
            }
            (Function::Store, PoolKind::Effects) => {
                let stored = self.store_effect_into(number as u32);
                stored || self.effect_store_choice.is_some()
            }
            (Function::Store, PoolKind::Views | PoolKind::Stages) if exists && !self.show.selection.is_empty() => {
                self.layout_store = Some((kind, number));
                true
            }
            (Function::Store, PoolKind::Views) => {
                self.store_view(number);
                true
            }
            (Function::Store, PoolKind::Stages) if exists => {
                if self.show.active_stage() == Some(number) {
                    self.show.update_stage();
                    self.message = Ok(format!("{name} updated with the places on the stage view"));
                } else {
                    self.message = Err(format!("Select fixtures to store them in {name}"));
                }
                true
            }
            (Function::Store, PoolKind::Stages) => {
                self.checkpoint();
                let ids = self.show.selection.clone();
                self.show.store_stage_of(number, &ids, false);
                let count = self.show.recall_stage(number);
                self.message = Ok(if count == 0 { format!("Stored {name} empty: select fixtures and Store or Assign to add them") } else { format!("Stored {name} with {count} fixtures at 0,0,0") });
                true
            }
            (Function::Store, PoolKind::Icons) => {
                self.icon_picker = Some(number);
                true
            }
            (Function::Store, PoolKind::Filters) => {
                let mut attributes: Vec<Attribute> = self.show.programmer.values().flat_map(|t| t.keys().map(|c| c.group())).collect();
                attributes.sort();
                attributes.dedup();
                if attributes.is_empty() {
                    attributes = Attribute::ALL.into_iter().skip(1).collect();
                }
                let names: Vec<&str> = attributes.iter().map(|a| a.name()).collect();
                let label = self.show.filters.get(&number).map_or_else(|| format!("Filter {number}"), |f| f.name.clone());
                self.message = Ok(format!("Stored {name}: {}", names.join(", ")));
                self.show.filters.insert(number, crate::show::Filter { name: label, attributes });
                true
            }
            (Function::Store, PoolKind::Worlds) if exists && !self.show.selection.is_empty() => {
                self.pool_store_choice = Some((kind, number));
                true
            }
            (Function::Store, PoolKind::Worlds) => {
                let ids = self.show.selection.clone();
                if ids.is_empty() {
                    self.message = Err("Select fixtures to store a World".into());
                    false
                } else {
                    self.message = Ok(format!("Stored {name} with {} fixtures", ids.len()));
                    self.show.worlds.insert(number, crate::show::World { name: format!("World {number}"), fixtures: ids });
                    true
                }
            }
            (Function::Store, PoolKind::Timers | PoolKind::Agenda | PoolKind::Profiles | PoolKind::Images | PoolKind::Gels | PoolKind::Timecode) => self.extra_store(kind, number),
            (Function::Store, PoolKind::Tricks) => {
                self.show.tricks.entry(number).or_insert_with(|| crate::show::LjTrick { name: format!("LJTrick {number}"), trick: Default::default() });
                self.trick_editor = Some(number);
                true
            }
            (Function::Store, PoolKind::Groups) => {
                let stored = self.show.store_group(number as u32, self.show.selection.clone());
                if stored {
                    self.message = Ok(format!("Stored {name} with {} fixtures", self.show.selection.len()));
                } else {
                    self.message = Err("Select fixtures to store a group".into());
                }
                stored
            }
            (Function::Store | Function::Move | Function::Copy, PoolKind::Sequences) | (Function::Store, PoolKind::Pages | PoolKind::Actions) => {
                self.message = Err(format!("{} does not work on {}s yet", function.name(), pool_name(kind)));
                false
            }
            _ if !exists && self.function_source.is_none() => {
                self.message = Err(format!("{name} is empty"));
                false
            }
            (Function::Delete, _) if self.delete_direct => {
                match self.pool_delete(kind, number) {
                    Ok(()) => self.message = Ok(format!("{name} deleted")),
                    Err(error) => self.message = Err(error),
                }
                true
            }
            (Function::Delete, _) => {
                self.delete_confirm = Some((kind, vec![number]));
                true
            }
            (Function::Label, _) => {
                let current = self.slot(kind, number).map(|s| s.name).unwrap_or_default();
                let field = match kind {
                    PoolKind::Preset(attribute) => Field::PresetName(attribute, number),
                    PoolKind::Effects => Field::EffectName(number as u32),
                    PoolKind::Views => Field::ViewName(number),
                    PoolKind::Stages => Field::StageName(number),
                    PoolKind::Pages => Field::PageName(number),
                    PoolKind::Sequences => Field::SequenceName(number as u32),
                    PoolKind::Groups => Field::PoolGroupName(number as u32),
                    PoolKind::Actions => Field::ActionName(number),
                    PoolKind::Icons => Field::IconName(number),
                    PoolKind::Filters => Field::FilterName(number),
                    PoolKind::Worlds => Field::WorldName(number),
                    PoolKind::Tricks => Field::TrickName(number),
                    PoolKind::Timers | PoolKind::Agenda | PoolKind::Profiles | PoolKind::Images | PoolKind::Gels | PoolKind::Timecode => Field::ItemName(kind, number),
                };
                self.entry = Some(Entry::letters(field, format!("Name for {name}"), current));
                true
            }
            (Function::Style, _) => false,
            (Function::Move | Function::Copy, _) => match self.function_source {
                None => {
                    self.function_source = Some((kind, number));
                    self.message = Ok(format!("{} {name}: now tap where it goes", function.name()));
                    false
                }
                Some((from_kind, _)) if from_kind != kind => {
                    self.message = Err(format!("Pick a place in the same {} pool", pool_name(from_kind)));
                    false
                }
                Some((_, from)) if from == number => {
                    self.message = Err("Pick a different place".into());
                    false
                }
                Some((_, from)) => {
                    let moving = function == Function::Move;
                    let verb = if moving { "moved" } else { "copied" };
                    if let Some((_, first, last)) = self.range_source.filter(|r| r.0 == kind) {
                        let count = last - first;
                        if number as u32 + count as u32 > POOL_SIZE as u32 {
                            self.message = Err(format!("Not enough places after {number}"));
                            return;
                        }
                        let order: Vec<u16> = if number > first { (0..=count).rev().collect() } else { (0..=count).collect() };
                        let mut moved = 0;
                        for offset in order {
                            let (source, target) = (first + offset, number + offset);
                            if source != target && self.slot(kind, source).is_some() && self.pool_copy(kind, source, target, moving) {
                                moved += 1;
                            }
                        }
                        self.message = Ok(format!("{moved} {}s {first} Thru {last} {verb} to {number}", pool_name(kind)));
                        true
                    } else {
                        self.pool_copy(kind, from, number, moving);
                        self.message = Ok(format!("{} {from} {verb} to {number}", pool_name(kind)));
                        true
                    }
                }
            },
        };
        if done {
            self.function = None;
            self.function_source = None;
            self.range_source = None;
            self.delete_direct = false;
            if self.line.starts_with("Store") || self.line.starts_with("Update") {
                self.line.clear();
            }
        }
    }
}

/// Where a panel sits on the current screen (pools are drawn from a copy).
/// The size of one place in the grid a one square pool opens.
fn pool_popup_cell(cell: Vec2) -> Vec2 {
    cell.max(vec2(72.0, 60.0))
}

/// Where the grid of a one square pool opens: the first side with room for it (right, left, below, above),
/// centred on the button, else the side with the most room. Also the way it opens, as a unit vector.
fn pool_popup_place(area: Rect, button: Rect, cell: Vec2) -> (Rect, Vec2) {
    let size = pool_popup_cell(cell) * 5.0 + Vec2::splat(8.0);
    let room = [area.right() - button.right(), button.left() - area.left(), area.bottom() - button.bottom(), button.top() - area.top()];
    let need = [size.x, size.x, size.y, size.y];
    let ways = [vec2(1.0, 0.0), vec2(-1.0, 0.0), vec2(0.0, 1.0), vec2(0.0, -1.0)];
    let side = (0..4).find(|&i| room[i] >= need[i]).unwrap_or_else(|| (0..4).max_by(|&i, &j| (room[i] / need[i]).total_cmp(&(room[j] / need[j]))).unwrap_or(0));
    let clamp = |v: f32, low: f32, high: f32| v.min(high).max(low);
    let centre_x = clamp(button.center().x - size.x / 2.0, area.left(), area.right() - size.x);
    let centre_y = clamp(button.center().y - size.y / 2.0, area.top(), area.bottom() - size.y);
    let min = match side {
        0 => egui::pos2(button.right(), centre_y),
        1 => egui::pos2(button.left() - size.x, centre_y),
        2 => egui::pos2(centre_x, button.bottom()),
        _ => egui::pos2(centre_x, button.top() - size.y),
    };
    let min = egui::pos2(clamp(min.x, area.left(), area.right() - size.x), clamp(min.y, area.top(), area.bottom() - size.y));
    (Rect::from_min_size(min, size), ways[side])
}
