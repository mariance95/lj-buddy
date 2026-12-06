use egui::{Id, RichText, vec2};

use super::Console;
use super::pools::{pool_name, style_key};
use super::programmer::Function;
use crate::command::{Action, Objects, Param};
use crate::effects::{Channel, Form, Path, Range};
use crate::screens::PoolKind;
use crate::show::{Attribute, POOL_SIZE};
use crate::theme::{DIM, PANEL2, RED, TEXT};

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Ref {
    Preset(Attribute, u16),
    Effect(u32),
    Group(u32),
}

impl Ref {
    fn kind(self) -> (PoolKind, u16) {
        match self {
            Ref::Preset(attribute, number) => (PoolKind::Preset(attribute), number),
            Ref::Effect(id) => (PoolKind::Effects, id as u16),
            Ref::Group(id) => (PoolKind::Groups, id as u16),
        }
    }

    fn label(self) -> String {
        match self {
            Ref::Preset(attribute, number) => format!("Preset {}.{number}", attribute.index()),
            Ref::Effect(id) => format!("Fx {id}"),
            Ref::Group(id) => format!("Group {id}"),
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub(super) struct CopyPlan {
    pub moving: bool,
    pub pairs: Vec<(Ref, Ref)>,
}

pub(super) fn attribute_channels(feature: u8, index: u8) -> Option<&'static [Channel]> {
    Some(match (feature, index) {
        (1, 1) => &[Channel::Dimmer],
        (1, 2) => &[Channel::Shutter],
        (2, 1) => &[Channel::Pan],
        (2, 2) => &[Channel::Tilt],
        (3, 1) => &[Channel::Gobo],
        (3, 2) => &[Channel::GoboRotation],
        (4, 1) => &[Channel::Red, Channel::Green, Channel::Blue],
        (4, 2) => &[Channel::ColourWheel],
        (4, 3) => &[Channel::White],
        (5, 1) => &[Channel::Prism],
        (5, 2) => &[Channel::PrismRotation],
        (5, 3) => &[Channel::Frost],
        (5, 4) => &[Channel::Iris],
        (6, 1) => &[Channel::Focus],
        (6, 2) => &[Channel::Zoom],
        (7, 1) => &[Channel::Control],
        (7, 2) => &[Channel::Speed],
        _ => return None,
    })
}

fn within(number: u32, from: u32, to: Option<u32>) -> bool {
    number >= from.max(1) && to.is_none_or(|to| number <= to)
}

impl Console {
    fn existing(&self, objects: Objects) -> Vec<Ref> {
        match objects {
            Objects::Presets { pool, from, to } => {
                let pools: Vec<Attribute> = match pool.and_then(Attribute::from_index) {
                    Some(attribute) => vec![attribute],
                    None if pool.is_some() => Vec::new(),
                    None => Attribute::ALL.to_vec(),
                };
                pools
                    .into_iter()
                    .flat_map(|attribute| {
                        self.show.pool(attribute).presets.keys().copied().filter(move |n| within(*n as u32, from as u32, to.map(|t| t as u32))).map(move |n| Ref::Preset(attribute, n))
                    })
                    .collect()
            }
            Objects::Effects { from, to, .. } => {
                self.show.effects.iter().map(|e| e.id).filter(|id| *id != crate::show::DRAFT && within(*id, from, to)).map(Ref::Effect).collect()
            }
            Objects::Groups { from, to } => self.show.pool_groups.keys().copied().filter(|id| within(*id, from, to)).map(Ref::Group).collect(),
        }
    }

    fn single(&self, objects: Objects) -> Result<Ref, String> {
        let one = match objects {
            Objects::Presets { pool: Some(pool), from, to } if from > 0 && to == Some(from) => {
                Attribute::from_index(pool).map(|attribute| Ref::Preset(attribute, from)).ok_or(format!("There is no preset type {pool}"))?
            }
            Objects::Effects { from, to, .. } if from > 0 && to == Some(from) => Ref::Effect(from),
            Objects::Groups { from, to } if from > 0 && to == Some(from) => Ref::Group(from),
            _ => return Err("Name one object, like Preset 4.1, Fx 2 or Group 3".into()),
        };
        Ok(one)
    }

    fn exists(&self, reference: Ref) -> bool {
        match reference {
            Ref::Preset(attribute, number) => self.show.pool(attribute).presets.contains_key(&number),
            Ref::Effect(id) => self.show.effect(id).is_some(),
            Ref::Group(id) => self.show.pool_groups.contains_key(&id),
        }
    }

    fn destinations(&self, to: Objects, count: usize) -> Result<Vec<Ref>, String> {
        let slots = |from: u32, end: Option<u32>| -> Vec<u32> {
            match end {
                Some(end) if count == 1 && end > from => (from..=end).collect(),
                _ => (from..from + count as u32).collect(),
            }
        };
        Ok(match to {
            Objects::Presets { pool: Some(pool), from, to } => {
                let attribute = Attribute::from_index(pool).ok_or(format!("There is no preset type {pool}"))?;
                slots(from.max(1) as u32, to.map(|t| t as u32)).into_iter().filter(|n| *n <= POOL_SIZE as u32).map(|n| Ref::Preset(attribute, n as u16)).collect()
            }
            Objects::Effects { from, to, .. } => slots(from.max(1), to).into_iter().map(Ref::Effect).collect(),
            Objects::Groups { from, to } => slots(from.max(1), to).into_iter().map(Ref::Group).collect(),
            Objects::Presets { pool: None, .. } => return Err("Copy needs a preset type, like Preset 4.5".into()),
        })
    }

    fn remove(&mut self, reference: Ref) {
        match reference {
            Ref::Preset(attribute, number) => {
                self.show.delete_preset(attribute, number);
            }
            Ref::Effect(id) => {
                self.show.remove_effect(id);
                if self.effect_edit == Some(id) {
                    self.effect_edit = None;
                }
            }
            Ref::Group(id) => {
                self.show.pool_groups.remove(&id);
            }
        }
        let (kind, number) = reference.kind();
        self.show.styles.remove(&style_key(kind, number));
        self.free_executors(kind, number);
    }

    fn copy_one(&mut self, from: Ref, to: Ref, merge: bool) -> bool {
        match (from, to) {
            (Ref::Preset(a, n), Ref::Preset(b, m)) => {
                let Some(source) = self.show.pool(a).presets.get(&n).cloned() else { return false };
                let pool = &mut self.show.pools.iter_mut().find(|p| p.attribute == b).unwrap().presets;
                match pool.get_mut(&m) {
                    Some(target) if merge => {
                        for (fixture, values) in source.values {
                            target.values.entry(fixture).or_default().merge(&values);
                        }
                        for fixture in source.fixtures {
                            if !target.fixtures.contains(&fixture) {
                                target.fixtures.push(fixture);
                            }
                        }
                        if let Some(common) = source.common {
                            target.common.get_or_insert_with(Default::default).merge(&common);
                        }
                    }
                    _ => {
                        pool.insert(m, source);
                    }
                }
                true
            }
            (Ref::Effect(a), Ref::Effect(b)) if merge && self.show.effect(b).is_some() => self.show.merge_effect(a, b),
            (Ref::Effect(a), Ref::Effect(b)) => self.show.copy_effect(a, b),
            (Ref::Group(a), Ref::Group(b)) => {
                let Some(source) = self.show.pool_groups.get(&a).cloned() else { return false };
                match self.show.pool_groups.get_mut(&b) {
                    Some(target) if merge => {
                        for fixture in source.fixtures {
                            if !target.fixtures.contains(&fixture) {
                                target.fixtures.push(fixture);
                            }
                        }
                    }
                    _ => {
                        self.show.pool_groups.insert(b, source);
                    }
                }
                true
            }
            _ => false,
        }
    }

    fn carry_out(&mut self, plan: CopyPlan, merge: bool) -> String {
        self.checkpoint();
        let mut done = 0;
        for (from, to) in &plan.pairs {
            if from != to && self.copy_one(*from, *to, merge) {
                done += 1;
            }
        }
        if plan.moving {
            let targets: Vec<Ref> = plan.pairs.iter().map(|p| p.1).collect();
            for (from, _) in &plan.pairs {
                if !targets.contains(from) {
                    self.remove(*from);
                }
            }
        }
        let verb = if plan.moving { "Moved" } else { "Copied" };
        let how = if merge { " (merged)" } else { "" };
        match plan.pairs.as_slice() {
            [(from, to)] => format!("{verb} {} to {}{how}", from.label(), to.label()),
            _ => format!("{verb} {done} objects{how}"),
        }
    }

    fn plan(&mut self, from: Objects, to: Objects, moving: bool) -> Result<String, String> {
        let sources = self.existing(from);
        if sources.is_empty() {
            return Err("Nothing to copy there".into());
        }
        let targets = self.destinations(to, sources.len())?;
        let pairs: Vec<(Ref, Ref)> = if sources.len() == 1 { targets.iter().map(|t| (sources[0], *t)).collect() } else { sources.iter().copied().zip(targets).collect() };
        let plan = CopyPlan { moving, pairs };
        if plan.pairs.iter().any(|(from, to)| from != to && self.exists(*to)) {
            self.copy_plan = Some(plan);
            return Ok("Some places are taken: choose Overwrite, Merge or Cancel".into());
        }
        Ok(self.carry_out(plan, false))
    }

    pub(super) fn copy_plan_dialog(&mut self, ctx: &egui::Context) {
        let Some(plan) = self.copy_plan.clone() else { return };
        let mut choice = None;
        let taken: Vec<String> = plan.pairs.iter().filter(|(f, t)| f != t && self.exists(*t)).map(|(_, t)| t.label()).collect();
        let modal = egui::Modal::new(Id::unique("copy-plan")).show(ctx, |ui| {
            ui.set_width(440.0);
            ui.label(RichText::new(format!("{} already in use", taken.join(", "))).size(17.0).strong());
            ui.label(RichText::new("Overwrite replaces them, Merge adds to what they have.").color(DIM()));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                for option in ["Overwrite", "Merge", "Cancel"] {
                    let fill = if option == "Cancel" { PANEL2() } else { RED };
                    if ui.add(egui::Button::new(RichText::new(option).size(16.0).color(TEXT())).fill(fill).min_size(vec2(130.0, 52.0))).clicked() {
                        choice = Some(option);
                    }
                }
            });
        });
        let Some(choice) = choice.or(modal.should_close().then_some("Cancel")) else { return };
        self.copy_plan = None;
        self.message = match choice {
            "Overwrite" => Ok(self.carry_out(plan, false)),
            "Merge" => Ok(self.carry_out(plan, true)),
            _ => Ok("Copy cancelled".into()),
        };
    }

    fn edit_effect(&mut self, id: u32, layer: u8, params: &[Param]) -> Result<String, String> {
        let forms = self.show.forms.clone();
        let effect = self.show.effect_mut(id).ok_or(format!("There is no Fx {id}"))?;
        let target = effect.layers.iter_mut().find(|l| l.target.group().index() == layer).ok_or(format!("Fx {id} has no layer {layer}"))?;
        let mut changed = Vec::new();
        for param in params {
            match param {
                Param::Form(number) => {
                    let index = (*number as usize).checked_sub(1).ok_or("Forms start at 1")?;
                    if target.target == crate::effects::Target::Position {
                        let paths: Vec<Path> = Path::BUILT_IN.iter().copied().chain(forms.iter().map(|f| Path::Custom(f.id))).collect();
                        target.path = *paths.get(index).ok_or(format!("There is no form {number}"))?;
                    } else {
                        let list: Vec<Form> = [Form::Sine, Form::SawUp, Form::SawDown, Form::Triangle, Form::Square, Form::Pwm].into_iter().chain(forms.iter().map(|f| Form::Custom(f.id))).collect();
                        target.form = *list.get(index).ok_or(format!("There is no form {number}"))?;
                    }
                    changed.push(format!("form {number}"));
                }
                Param::Range(name, a, b) => {
                    let slot = match name.as_str() {
                        "speed" | "bpm" => &mut target.speed,
                        "phase" => &mut target.phase,
                        "width" => &mut target.width,
                        "size" => &mut target.size,
                        "high" => &mut target.high,
                        "low" => &mut target.low,
                        "attack" => &mut target.attack,
                        "release" => &mut target.release,
                        "duty" => &mut target.duty,
                        "softness" => &mut target.softness,
                        other => return Err(format!("Unknown effect option /{other}")),
                    };
                    *slot = Range { from: *a, to: *b };
                    changed.push(if a == b { format!("{name} {a}") } else { format!("{name} {a}..{b}") });
                }
            }
        }
        Ok(format!("Fx {id}.{layer}: {}", changed.join(", ")))
    }

    fn action_locked(&self, action: &Action) -> Option<String> {
        let refs: Vec<Ref> = match action {
            Action::Delete(o) | Action::Label(o, _) | Action::Style(o) => self.existing(*o),
            Action::Store(o) | Action::Edit(o) => self.single(*o).into_iter().collect(),
            Action::Copy(from, to) | Action::CopyStyle(from, to) => self.destinations(*to, self.existing(*from).len().max(1)).unwrap_or_default(),
            Action::Move(from, to) => {
                let mut all = self.existing(*from);
                all.extend(self.destinations(*to, all.len().max(1)).unwrap_or_default());
                all
            }
            Action::EditEffect { effect, .. } => vec![Ref::Effect(*effect)],
            Action::Assign(_, page, exec) | Action::AssignMaster(_, page, exec) => {
                let page = page.unwrap_or(self.page);
                return self.exec_locked(page, *exec).then(|| format!("Exec {page}.{exec} is locked"));
            }
            _ => Vec::new(),
        };
        refs.into_iter().find(|r| {
            let (kind, number) = r.kind();
            self.slot_locked(kind, number)
        }).map(|r| format!("{} is locked", r.label()))
    }

    pub(super) fn run_action(&mut self, action: Action) -> Result<String, String> {
        if let Some(reason) = self.action_locked(&action) {
            return Err(reason);
        }
        match action {
            Action::ClearScreens { from, to, thru } => self.clear_screens(from, to, thru),
            Action::CopyScreen { from, to, moving } => self.copy_screen(from, to, moving),
            Action::LabelScreen(number, name) => self.label_screen(number, name),
            Action::ScreenStyle(number, open) => self.screen_style(number, open),
            Action::DeleteSelection => self.delete_selection(),
            Action::Lock(verb, target) => {
                let keys = self.lock_keys(&target)?;
                self.run_lock(verb, keys)
            }
            Action::Park(on, ids) => self.park(on, ids),
            Action::AssignIcon(icon, target) => {
                let keys = match target {
                    crate::command::IconTarget::Fixtures(ids) => ids.iter().map(|id| format!("fixture/{id}")).collect(),
                    crate::command::IconTarget::Pool(target) => self.lock_keys(&target)?,
                };
                if keys.iter().any(|k| !k.contains('/')) {
                    return Err("Name the number too, like Group 2 or Preset 4.1".into());
                }
                let result = self.link_icon(icon, &keys);
                if result.is_ok() {
                    self.function = None;
                    self.function_source = None;
                }
                result
            }
            Action::AssignView(ids, number) => {
                if !self.show.views.contains_key(&number) {
                    return Err(format!("View {number} is empty: store it first"));
                }
                if self.view_locked(Some(number)) {
                    return Err(format!("View {number} is locked"));
                }
                self.checkpoint();
                let added = self.show.assign_view(&ids, number);
                Ok(format!("{added} fixtures assigned to View {number}"))
            }
            Action::Delete(objects) => {
                let found = self.existing(objects);
                if found.is_empty() {
                    return Err("Nothing to delete there".into());
                }
                self.checkpoint();
                for reference in &found {
                    self.remove(*reference);
                }
                Ok(format!("Deleted {} objects", found.len()))
            }
            Action::Copy(from, to) => self.plan(from, to, false),
            Action::Move(from, to) => self.plan(from, to, true),
            Action::CopyStyle(from, to) => {
                let (kind, number) = self.single(from)?.kind();
                let style = self.show.styles.get(&style_key(kind, number)).cloned().ok_or(format!("{} {number} has no style", pool_name(kind)))?;
                self.checkpoint();
                let targets = self.destinations(to, 1)?;
                for target in &targets {
                    let (kind, number) = target.kind();
                    self.show.styles.insert(style_key(kind, number), style.clone());
                }
                Ok(format!("Style copied to {} objects", targets.len()))
            }
            Action::Label(objects, name) => {
                let reference = self.single(objects)?;
                if !self.exists(reference) {
                    return Err(format!("{} is empty", reference.label()));
                }
                let (kind, number) = reference.kind();
                match name {
                    Some(name) => {
                        self.checkpoint();
                        match reference {
                            Ref::Preset(attribute, number) => self.show.pools.iter_mut().find(|p| p.attribute == attribute).unwrap().presets.get_mut(&number).unwrap().name = name.clone(),
                            Ref::Effect(id) => self.show.effect_mut(id).unwrap().name = name.clone(),
                            Ref::Group(id) => self.show.pool_groups.get_mut(&id).unwrap().name = name.clone(),
                        }
                        Ok(format!("{} is now \"{name}\"", reference.label()))
                    }
                    None => {
                        self.function = Some(Function::Label);
                        self.pool_function(kind, number);
                        Ok(format!("Name for {}", reference.label()))
                    }
                }
            }
            Action::Style(objects) => {
                let reference = self.single(objects)?;
                if !self.exists(reference) {
                    return Err(format!("{} is empty", reference.label()));
                }
                self.checkpoint();
                let (kind, number) = reference.kind();
                self.style_editor = Some(super::history::StyleTarget::Slot(kind, number));
                Ok(format!("Drawing the style of {}", reference.label()))
            }
            Action::Edit(objects) => {
                let (kind, number) = self.single(objects)?.kind();
                self.slot_edit(kind, number);
                Ok(format!("Editing {} {number}", pool_name(kind)))
            }
            Action::Store(objects) => {
                let reference = self.single(objects)?;
                let (kind, number) = reference.kind();
                self.function = Some(Function::Store);
                self.pool_function(kind, number);
                Ok(format!("Store {}", reference.label()))
            }
            Action::Assign(objects, page, exec) => {
                let (kind, number) = self.single(objects)?.kind();
                let current = self.page;
                if let Some(page) = page {
                    self.page = page;
                }
                self.function = Some(Function::Assign);
                self.function_source = Some((kind, number));
                self.exec_function(exec);
                self.page = current;
                Ok(format!("{} {number} on Exec {}.{exec}", pool_name(kind), page.unwrap_or(current)))
            }
            Action::AssignMaster(number, page, exec) => self.assign_master(number, page, exec),
            Action::AssignLayout(objects) => {
                let refs = self.existing(objects);
                let Some(first) = refs.first() else { return Err("Those objects are empty".into()) };
                self.function = Some(Function::Assign);
                self.function_source = Some(first.kind());
                self.layout_assign = refs.iter().map(|r| r.kind()).collect();
                Ok(format!("Assign {} objects: tap a 2D view to place them", refs.len()))
            }
            Action::Run(objects) => match self.single(objects)? {
                Ref::Effect(id) if self.show.effect(id).is_some() => {
                    let now = self.now;
                    self.effect_tap(id, now);
                    self.message.clone()
                }
                reference => Err(format!("{} is empty", reference.label())),
            },
            Action::Switch(on, objects, exec) => {
                let now = self.now;
                if let Some((page, index)) = exec {
                    let current = self.page;
                    if let Some(page) = page {
                        self.page = page;
                    }
                    self.function = Some(if on { Function::On } else { Function::Off });
                    self.exec_function(index);
                    self.page = current;
                    self.function = None;
                    return self.message.clone();
                }
                let found = objects.map(|o| self.existing(o)).unwrap_or_default();
                let effects: Vec<u32> = found.iter().filter_map(|r| if let Ref::Effect(id) = r { Some(*id) } else { None }).collect();
                if effects.is_empty() {
                    return Err("On and Off work on effects and executors".into());
                }
                for id in &effects {
                    if on {
                        if !self.show.effect(*id).is_some_and(|e| e.running()) {
                            let _ = self.show.start_effect(*id, now);
                        }
                    } else {
                        self.show.stop_effect(*id, now);
                    }
                }
                Ok(format!("{} effects {}", effects.len(), if on { "on" } else { "off" }))
            }
            Action::EditEffect { effect, layer, params } => {
                self.checkpoint();
                self.edit_effect(effect, layer, &params)
            }
            Action::Attribute { feature, index, values } => {
                let channels = attribute_channels(feature, index).ok_or(format!("There is no attribute {feature}.{index}"))?;
                if self.show.selection.is_empty() {
                    return Err("Select fixtures first".into());
                }
                let mut changed = 0;
                for (position, channel) in channels.iter().enumerate() {
                    let value = values.get(position).or(values.last()).copied().unwrap_or(0.0);
                    changed = changed.max(self.show.set_channel(*channel, value));
                }
                let shown: Vec<String> = values.iter().map(|v| crate::show::value_text(*v)).collect();
                Ok(format!("Att {feature}.{index} at {} on {changed} fixtures", shown.join("/")))
            }
        }
    }
}
