use std::collections::{BTreeMap, BTreeSet};

use egui::{Align, Id, Layout, RichText, Ui, vec2};

use super::programmer::Function;
use super::setup::{Entry, Field, big_button, value_button};
use super::{Console, pools::pool_name};
use crate::playback::{Action, Assignment, Contribution, ExecState, Executor, FaderMode, Hold, Priority, Trigger, Values};
use crate::screens::{FaderScreen, PoolKind};
use crate::show::{Kind, Look};
use crate::theme::{DIM, ERROR, GREEN, RED, TEXT};

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum ExecTab {
    Actions,
    Priority,
    Cues,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct ExecEditor {
    pub page: u16,
    pub index: u32,
    pub tab: ExecTab,
    pub cue: Option<usize>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum CueParam {
    Time,
    Fade,
    Delay,
}

impl CueParam {
    pub(super) fn name(self) -> &'static str {
        match self {
            CueParam::Time => "Time",
            CueParam::Fade => "Fade",
            CueParam::Delay => "Delay",
        }
    }
}

impl Console {
    pub(super) fn exec_is_fader(&self, index: u32) -> bool {
        let mut first = 1;
        for screen in &self.fader_screens {
            let count = screen.count();
            if (first..first + count).contains(&index) {
                return matches!(screen, FaderScreen::Faders { .. });
            }
            first += count;
        }
        false
    }

    pub(super) fn executor(&self, page: u16, index: u32) -> Executor {
        self.pages.get(&page).and_then(|p| p.executors.get(&index)).cloned().unwrap_or_else(|| if self.exec_is_fader(index) { Executor::fader() } else { Executor::button() })
    }

    fn default_executor(&self, fader: bool) -> Executor {
        let saved = if fader { &self.show.exec_defaults.fader } else { &self.show.exec_defaults.button };
        let mut executor = saved.clone().unwrap_or_else(|| if fader { Executor::fader() } else { Executor::button() });
        executor.assignment = Assignment::Empty;
        executor
    }

    pub(super) fn executor_mut(&mut self, page: u16, index: u32) -> &mut Executor {
        let fader = self.exec_is_fader(index);
        let default = self.default_executor(fader);
        let page = self.pages.entry(page).or_insert_with(|| crate::screens::Page::new(page));
        page.executors.entry(index).or_insert(default)
    }

    pub(super) fn exec_state(&self, page: u16, index: u32) -> ExecState {
        self.playback.get(&(page, index)).cloned().unwrap_or_default()
    }

    pub(super) fn fader_level(&self, page: u16, index: u32) -> Option<f32> {
        if !self.exec_is_fader(index) {
            return None;
        }
        // Group and speed masters live in the show, so every fader that runs them moves together.
        Some(match self.executor(page, index).assignment {
            Assignment::Group(group) => self.group_level(group),
            Assignment::MSpeed(number) => self.show.masters.get(number as usize - 1).map_or(0.0, |m| m.bpm / crate::show::MASTER_BPM),
            _ => self.pages.get(&page).and_then(|p| p.levels.get(&index)).copied().unwrap_or(0.0),
        })
    }

    pub(super) fn group_level(&self, group: u32) -> f32 {
        self.show.group_levels.get(&group).copied().unwrap_or(1.0)
    }

    pub(super) fn set_group_level(&mut self, group: u32, level: f32) {
        self.show.group_levels.insert(group, level.clamp(0.0, 1.0));
    }

    /// Flash, Full or Black held on a group master (from M. Groups or an executor); None lets go.
    pub(super) fn group_hold(&mut self, group: u32, hold: Option<Hold>) {
        match hold {
            Some(Hold::Full) => self.set_group_level(group, 1.0),
            Some(hold) => {
                self.group_holds.insert(group, hold);
            }
            None => {
                self.group_holds.remove(&group);
            }
        }
    }

    pub(super) fn exec_name(&self, page: u16, index: u32) -> String {
        match self.executor(page, index).assignment {
            Assignment::Empty => String::new(),
            Assignment::Group(id) => self.show.pool_groups.get(&id).map(|g| g.name.clone()).or_else(|| self.show.groups.iter().find(|g| g.id == id).map(|g| g.name.clone())).unwrap_or_else(|| "Group".into()),
            Assignment::MSpeed(number) => self.show.masters.get(number as usize - 1).map_or_else(|| format!("MSpeed {number}"), |m| m.name.clone()),
            Assignment::Sequence(id) => self.show.sequences.get(&id).map_or("Sequence".into(), |s| s.name.clone()),
            Assignment::Effect(id) => self.show.effect(id).map_or("Effect".into(), |e| e.name.clone()),
            Assignment::Preset { attribute, number, .. } => self.show.pool(attribute).presets.get(&number).map_or("Preset".into(), |p| p.name.clone()),
        }
    }

    pub(super) fn exec_values(&self, executor: &Executor, state: &ExecState, now: f64) -> BTreeMap<u32, Values> {
        if !state.shown() {
            return BTreeMap::new();
        }
        match &executor.assignment {
            Assignment::Sequence(id) => self
                .show
                .sequences
                .get(id)
                .map(|s| if s.cues.iter().any(|c| c.common.is_some()) { state.values(&self.show.expand_common(s), now) } else { state.values(s, now) })
                .unwrap_or_default(),
            Assignment::Preset { attribute, number, fixtures } => {
                let Some(preset) = self.show.pool(*attribute).presets.get(number) else { return BTreeMap::new() };
                fixtures
                    .iter()
                    .filter_map(|id| self.show.fixture(*id))
                    .map(|f| (f.id, self.show.preset_values_for(*attribute, *number, f.id).unwrap_or_else(|| crate::show::preset_values(&preset.value, f.kind))))
                    .filter(|(_, v)| !v.is_empty())
                    .collect()
            }
            _ => BTreeMap::new(),
        }
    }

    /// Master speed `number` (1 is the first) at `bpm`; the faders that run it follow.
    pub(super) fn set_master_bpm(&mut self, number: u8, bpm: f32) {
        let bpm = bpm.clamp(0.0, crate::show::MASTER_BPM);
        let Some(master) = self.show.masters.get_mut(number as usize - 1) else { return };
        master.bpm = bpm;
        for page in self.pages.values_mut() {
            let faders: Vec<u32> = page.executors.iter().filter(|(_, e)| e.assignment == Assignment::MSpeed(number)).map(|(i, _)| *i).collect();
            for index in faders {
                page.levels.insert(index, bpm / crate::show::MASTER_BPM);
            }
        }
    }

    /// Assign MSpeed n At Exec p.e.
    pub(super) fn assign_master(&mut self, number: u8, page: Option<u16>, index: u32) -> Result<String, String> {
        let page = page.unwrap_or(self.page);
        let Some(bpm) = self.show.masters.get(number as usize - 1).map(|m| m.bpm) else {
            return Err(format!("There is no MSpeed {number}: add masters with + in Masters"));
        };
        if self.exec_locked(page, index) {
            return Err(format!("Exec {page}.{index} is locked"));
        }
        self.checkpoint();
        let level = bpm / crate::show::MASTER_BPM;
        let fader = self.exec_is_fader(index);
        let executor = self.executor_mut(page, index);
        executor.assignment = Assignment::MSpeed(number);
        executor.actions = if fader { [Action::Learn, Action::Rate1, Action::None, Action::None, Action::None] } else { [Action::Learn, Action::None, Action::None, Action::None, Action::None] };
        self.playback.remove(&(page, index));
        if fader {
            self.pages.entry(page).or_insert_with(|| crate::screens::Page::new(page)).levels.insert(index, level);
        }
        Ok(format!("MSpeed {number} on Exec {page}.{index}"))
    }

    fn base_bpm(&self, executor: &Executor) -> f32 {
        match executor.assignment {
            Assignment::Effect(id) => self.show.effect(id).and_then(|e| e.layers.first()).map_or(60.0, |l| l.speed.from),
            _ => 60.0,
        }
    }

    pub(super) fn go(&mut self, page: u16, index: u32, step: i32, now: f64) {
        self.tc_note_go(page, index, step);
        let executor = self.executor(page, index);
        let state = self.exec_state(page, index);
        let shown = self.exec_values(&executor, &state, now);
        let state = self.playback.entry((page, index)).or_default();
        match &executor.assignment {
            Assignment::Sequence(id) => {
                let count = self.show.sequences.get(id).map_or(0, |s| s.cues.len());
                if count == 0 {
                    return;
                }
                let target = if !state.active && step > 0 {
                    0
                } else if step > 0 {
                    (state.cue + 1) % count
                } else {
                    state.cue.saturating_sub(1)
                };
                state.go_to(target, now, shown);
            }
            _ => state.active = step > 0,
        }
    }

    pub(super) fn exec_press(&mut self, page: u16, index: u32, action: Action, now: f64) {
        // A group executor drives the group master: Full pushes it up, Flash and Black hold.
        if let Assignment::Group(group) = self.executor(page, index).assignment {
            let hold = match action {
                Action::Full => Some(Hold::Full),
                Action::Flash => Some(Hold::Flash),
                Action::Black => Some(Hold::Black),
                _ => None,
            };
            if hold.is_some() {
                self.group_hold(group, hold);
            }
            return;
        }
        let hold = match action {
            Action::Flash => Hold::Flash,
            Action::Temp => Hold::Temp,
            Action::Full => Hold::Full,
            Action::Black => Hold::Black,
            _ => return,
        };
        let state = self.playback.entry((page, index)).or_default();
        if !state.active && hold != Hold::Black {
            state.from.clear();
            state.started = now;
            state.cue = 0;
        }
        state.hold = Some(hold);
    }

    pub(super) fn exec_release(&mut self, page: u16, index: u32) {
        if let Assignment::Group(group) = self.executor(page, index).assignment {
            self.group_hold(group, None);
        }
        if let Some(state) = self.playback.get_mut(&(page, index)) {
            state.hold = None;
        }
    }

    pub(super) fn exec_action(&mut self, page: u16, index: u32, action: Action, now: f64) {
        let executor = self.executor(page, index);
        match action {
            Action::GoPlus => self.go(page, index, 1, now),
            Action::GoMinus => self.go(page, index, -1, now),
            Action::Toggle => {
                if self.exec_state(page, index).active {
                    self.playback.entry((page, index)).or_default().active = false;
                } else {
                    self.go(page, index, 1, now);
                }
            }
            Action::Rate1 if matches!(executor.assignment, Assignment::MSpeed(_)) => {
                let Assignment::MSpeed(number) = executor.assignment else { return };
                self.set_master_bpm(number, crate::show::DEFAULT_BPM);
                self.message = Ok(format!("MSpeed {number} back to {:.0} BPM", crate::show::DEFAULT_BPM));
            }
            Action::Rate1 => {
                self.playback.entry((page, index)).or_default().rate = 1.0;
                self.message = Ok(format!("Exec {page}.{index} back to its own speed"));
            }
            Action::Learn if matches!(executor.assignment, Assignment::MSpeed(_)) => {
                let Assignment::MSpeed(number) = executor.assignment else { return };
                if let Some(bpm) = self.playback.entry((page, index)).or_default().tap(now, 60.0) {
                    self.set_master_bpm(number, bpm);
                    self.message = Ok(format!("MSpeed {number} at {bpm:.0} BPM"));
                }
            }
            Action::Learn => {
                let base = self.base_bpm(&executor);
                if let Some(bpm) = self.playback.entry((page, index)).or_default().tap(now, base) {
                    self.message = Ok(format!("Exec {page}.{index} at {bpm:.0} BPM"));
                }
            }
            _ => {}
        }
    }

    fn footprint(&self, page: u16, index: u32, now: f64) -> BTreeSet<(u32, u8)> {
        let executor = self.executor(page, index);
        let mut state = self.exec_state(page, index);
        state.active = true;
        self.exec_values(&executor, &state, now)
            .iter()
            .flat_map(|(id, values)| values.attributes().into_iter().map(move |a| (*id, a.index())))
            .collect()
    }

    pub(super) fn exec_fader(&mut self, page: u16, index: u32, level: f32, now: f64) {
        if let Assignment::Group(group) = self.executor(page, index).assignment {
            self.set_group_level(group, level);
            return;
        }
        if let Assignment::MSpeed(number) = self.executor(page, index).assignment {
            self.pages.entry(page).or_insert_with(|| crate::screens::Page::new(page)).levels.insert(index, level);
            if let Some(master) = self.show.masters.get_mut(number as usize - 1) {
                master.bpm = (level * crate::show::MASTER_BPM).round();
            }
            return;
        }
        let previous = self.fader_level(page, index).unwrap_or(0.0);
        self.pages.entry(page).or_insert_with(|| crate::screens::Page::new(page)).levels.insert(index, level);
        let active = self.exec_state(page, index).active;
        if level > 0.0 && !active {
            self.go(page, index, 1, now);
        } else if level <= 0.0 && active {
            self.playback.entry((page, index)).or_default().active = false;
        }
        let executor = self.executor(page, index);
        if executor.mode == FaderMode::Crossfade && level >= 1.0 && previous < 1.0 {
            let mine = self.footprint(page, index, now);
            let others: Vec<(u16, u32)> = self.playback.iter().filter(|(key, state)| **key != (page, index) && state.active).map(|(key, _)| *key).collect();
            for (other_page, other) in others {
                if !self.footprint(other_page, other, now).is_disjoint(&mine) {
                    self.playback.entry((other_page, other)).or_default().active = false;
                }
            }
        }
    }

    pub(super) fn playback_tick(&mut self, now: f64) {
        let keys: Vec<(u16, u32)> = self.playback.keys().copied().collect();
        for (page, index) in &keys {
            if let Assignment::Sequence(id) = self.executor(*page, *index).assignment
                && let Some(sequence) = self.show.sequences.get(&id)
                && let Some(state) = self.playback.get_mut(&(*page, *index))
            {
                state.auto_advance(sequence, now);
            }
        }
        let mut wanted: BTreeMap<u32, (f32, f32)> = BTreeMap::new();
        for (number, page) in &self.pages {
            for (index, executor) in &page.executors {
                let state = self.exec_state(*number, *index);
                let level = state.level(self.fader_level(*number, *index));
                if !state.shown() || level <= 0.0 {
                    continue;
                }
                match executor.assignment {
                    Assignment::Effect(id) => {
                        wanted.insert(id, (level, state.rate));
                    }
                    Assignment::Sequence(sequence) => {
                        for id in self.show.sequences.get(&sequence).and_then(|s| s.cues.get(state.cue)).map(|c| c.effects.clone()).unwrap_or_default() {
                            wanted.insert(id, (level, state.rate));
                        }
                    }
                    _ => {}
                }
            }
        }
        let preview = self.show.effect(crate::show::DRAFT).map(|e| (e.running(), e.scope == crate::effects::Scope::Selective && !e.fixtures.is_empty()));
        match preview {
            Some((false, true)) => {
                let _ = self.show.start_effect(crate::show::DRAFT, now);
            }
            Some((true, false)) => {
                if let Some(draft) = self.show.effect_mut(crate::show::DRAFT) {
                    draft.run = None;
                }
            }
            _ => {}
        }
        for (id, (level, rate)) in &wanted {
            if self.show.effect(*id).is_some_and(|e| !e.running()) {
                let _ = self.show.start_effect(*id, now);
                self.exec_effects.insert(*id);
            }
            if let Some(effect) = self.show.effect_mut(*id) {
                effect.master = *level;
                effect.rate = *rate;
            }
        }
        let released: Vec<u32> = self.exec_effects.iter().copied().filter(|id| !wanted.contains_key(id)).collect();
        for id in released {
            self.show.stop_effect(id, now);
            if let Some(effect) = self.show.effect_mut(id) {
                effect.master = 1.0;
                effect.rate = 1.0;
            }
            self.exec_effects.remove(&id);
        }
    }

    pub(super) fn cue_attributes(&self, now: f64) -> BTreeSet<(u32, crate::show::Attribute)> {
        let mut found = BTreeSet::new();
        for (number, page) in &self.pages {
            for (index, executor) in &page.executors {
                let state = self.exec_state(*number, *index);
                for (id, values) in self.exec_values(executor, &state, now) {
                    for attribute in values.attributes() {
                        found.insert((id, attribute));
                    }
                }
            }
        }
        found
    }

    pub(super) fn live(&self, now: f64) -> Vec<Look> {
        self.looks(now, true)
    }

    /// What the 2D view draws for its layer: Value (no effects, masters or park), Output, or DMX (Output in bytes).
    pub(super) fn layer_looks(&self, now: f64, layer: crate::show::LayoutLayer) -> Vec<Look> {
        match layer {
            crate::show::LayoutLayer::Value => self.looks(now, false),
            crate::show::LayoutLayer::Output => self.looks(now, true),
            crate::show::LayoutLayer::Dmx => {
                let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() / 255.0;
                let mut looks = self.looks(now, true);
                for look in &mut looks {
                    look.dimmer = byte(look.dimmer);
                }
                looks
            }
        }
    }

    fn looks(&self, now: f64, output: bool) -> Vec<Look> {
        let mut layers = Vec::new();
        let mut masters = Vec::new();
        for (number, page) in &self.pages {
            for (index, executor) in &page.executors {
                let state = self.exec_state(*number, *index);
                let fader = self.fader_level(*number, *index);
                match executor.assignment {
                    Assignment::Sequence(_) | Assignment::Preset { .. } if state.shown() => {
                        let values = self.exec_values(executor, &state, now);
                        layers.push(Contribution { priority: executor.priority, mode: executor.mode, level: state.level(fader), values });
                    }
                    _ => {}
                }
            }
        }
        for (group, members) in self.show.pool_groups.iter().map(|(id, g)| (*id, &g.fixtures)) {
            let level = match self.group_holds.get(&group) {
                Some(Hold::Flash | Hold::Full | Hold::Temp) => 1.0,
                Some(Hold::Black) => 0.0,
                None => self.group_level(group),
            };
            if level < 1.0 {
                masters.push((members.clone(), level));
            }
        }
        let master = if self.blackout { 0.0 } else { self.master };
        if master < 1.0 {
            masters.push((self.show.fixtures.iter().map(|f| f.id).collect(), master));
        }
        if !output {
            return self.show.values_with(&layers);
        }
        let mut looks = self.show.live_with(now, &layers, &masters);
        for look in &mut looks {
            if let Some(parked) = self.show.parked.get(&look.id) {
                *look = parked.clone();
            }
        }
        looks
    }

    pub(super) fn exec_running(&self) -> bool {
        self.playback.iter().any(|((page, index), state)| state.shown() && matches!(self.executor(*page, *index).assignment, Assignment::Sequence(_)))
    }

    fn programmer_effects(&mut self) -> Vec<u32> {
        if self.show.effect(crate::show::DRAFT).is_none() {
            return Vec::new();
        }
        let slot = (1..).find(|n| self.show.effect(*n).is_none()).unwrap();
        self.show.store_effect(crate::show::DRAFT, slot);
        if self.effect_edit == Some(crate::show::DRAFT) {
            self.effect_edit = None;
        }
        vec![slot]
    }

    fn programmer_or_selection(&self) -> BTreeMap<u32, Values> {
        let values = self.show.programmer_values();
        if !values.is_empty() {
            return values;
        }
        self.show
            .fixtures
            .iter()
            .filter(|f| self.show.is_selected(f.id))
            .map(|f| {
                let spot = f.kind == Kind::Spot;
                (f.id, Values { dimmer: Some(f.dimmer), pan: spot.then_some(f.pan), tilt: spot.then_some(f.tilt), colour: Some(f.colour.clone()), ..Default::default() })
            })
            .collect()
    }

    pub(super) fn exec_function(&mut self, index: u32) -> bool {
        let Some(function) = self.function else { return false };
        let page = self.page;
        if self.lock_function().is_some() {
            return self.lock_tap(vec![format!("exec/{page}.{index}")]);
        }
        if matches!(function, Function::Store | Function::Assign | Function::Delete | Function::Copy | Function::Move | Function::Edit | Function::Label) && self.refuse(self.exec_locked(page, index), format!("Exec {page}.{index}")) {
            self.function = None;
            return true;
        }
        if matches!(function, Function::Store | Function::Assign | Function::Delete) {
            self.checkpoint();
        }
        let label = format!("Exec {page}.{index}");
        match function {
            Function::Store => {
                let values = self.programmer_or_selection();
                let common = (!self.show.universal.is_empty()).then(|| self.show.universal.clone());
                match self.executor(page, index).assignment {
                    Assignment::Sequence(id) if self.show.sequences.get(&id).is_some_and(|s| !s.cues.is_empty()) => {
                        self.store_choice = Some((page, index));
                    }
                    _ => {
                        let effects = self.programmer_effects();
                        if self.executor(page, index).assignment == Assignment::Empty {
                            let default = self.default_executor(self.exec_is_fader(index));
                            *self.executor_mut(page, index) = default;
                        }
                        let id = self.show.new_sequence(None);
                        let sequence = self.show.sequences.get_mut(&id).unwrap();
                        sequence.add_cue(values);
                        sequence.cues[0].effects = effects;
                        sequence.cues[0].common = common;
                        self.executor_mut(page, index).assignment = Assignment::Sequence(id);
                        self.message = Ok(format!("Cue 1 stored in {label} (Sequence {id})"));
                    }
                }
            }
            Function::Assign => match self.function_source {
                Some((kind, number)) => {
                    let assignment = match kind {
                        PoolKind::Groups => Assignment::Group(number as u32),
                        PoolKind::Effects => Assignment::Effect(number as u32),
                        PoolKind::Sequences => Assignment::Sequence(number as u32),
                        PoolKind::Preset(attribute) if !self.show.selection.is_empty() => {
                            Assignment::Preset { attribute, number, fixtures: self.show.selection.clone() }
                        }
                        PoolKind::Preset(_) => {
                            self.message = Err("Select the fixtures for the preset first".into());
                            return true;
                        }
                        _ => {
                            self.message = Err(format!("{}s can not go on an executor", pool_name(kind)));
                            return true;
                        }
                    };
                    let fader = self.exec_is_fader(index);
                    let group = matches!(assignment, Assignment::Group(_));
                    let executor = self.executor_mut(page, index);
                    if group {
                        // A group master only dims its group: Full, Flash and Black.
                        executor.actions = if fader { [Action::Full, Action::Flash, Action::Black, Action::None, Action::None] } else { [Action::Flash, Action::None, Action::None, Action::None, Action::None] };
                        executor.mode = FaderMode::Crossfade;
                    }
                    if matches!(assignment, Assignment::Effect(_)) {
                        executor.mode = FaderMode::Temp;
                    }
                    executor.assignment = assignment;
                    self.playback.remove(&(page, index));
                    self.message = Ok(format!("{} {number} assigned to {label}", pool_name(kind)));
                }
                None => {
                    self.message = Err("Assign: tap a group, effect, sequence or preset first, then the executor".into());
                    return true;
                }
            },
            Function::Edit => {
                self.line.clear();
                self.checkpoint();
                self.open_exec_editor(page, index, None);
            }
            Function::On => {
                let now = self.now;
                if !self.exec_state(page, index).active {
                    self.exec_action(page, index, crate::playback::Action::GoPlus, now);
                }
                self.message = Ok(format!("{label} on"));
            }
            Function::Off => {
                if let Some(state) = self.playback.get_mut(&(page, index)) {
                    state.active = false;
                    state.hold = None;
                }
                self.message = Ok(format!("{label} off"));
            }
            Function::Copy | Function::Move => {
                let moving = function == Function::Move;
                match self.copy_source {
                    Some(super::CopySource::Exec(from_page, from)) if (from_page, from) != (page, index) => {
                        let executor = self.executor(from_page, from);
                        let level = self.pages.get(&from_page).and_then(|p| p.levels.get(&from)).copied();
                        *self.executor_mut(page, index) = executor;
                        if let Some(level) = level {
                            self.pages.entry(page).or_insert_with(|| crate::screens::Page::new(page)).levels.insert(index, level);
                        }
                        if moving {
                            self.executor_mut(from_page, from).assignment = Assignment::Empty;
                            self.playback.remove(&(from_page, from));
                        }
                        self.copy_source = None;
                        self.message = Ok(format!("Exec {from_page}.{from} {} to {label}", if moving { "moved" } else { "copied" }));
                    }
                    _ => {
                        self.copy_source = Some(super::CopySource::Exec(page, index));
                        self.message = Ok(format!("{label}: now tap where it goes"));
                        return true;
                    }
                }
            }
            Function::Delete => {
                self.executor_mut(page, index).assignment = Assignment::Empty;
                self.playback.remove(&(page, index));
                self.message = Ok(format!("{label} cleared"));
            }
            _ => {
                self.message = Err(format!("{} does not work on executors yet", function.name()));
                return true;
            }
        }
        self.function = None;
        self.function_source = None;
        if self.line.starts_with("Store") {
            self.line.clear();
        }
        true
    }

    pub(super) fn free_executors(&mut self, kind: PoolKind, number: u16) {
        let gone = |assignment: &Assignment| match (kind, assignment) {
            (PoolKind::Effects, Assignment::Effect(id)) | (PoolKind::Groups, Assignment::Group(id)) | (PoolKind::Sequences, Assignment::Sequence(id)) => *id == number as u32,
            (PoolKind::Preset(a), Assignment::Preset { attribute, number: n, .. }) => *attribute == a && *n == number,
            _ => false,
        };
        let mut freed = Vec::new();
        for (page, contents) in &mut self.pages {
            for (index, executor) in &mut contents.executors {
                if gone(&executor.assignment) {
                    executor.assignment = Assignment::Empty;
                    freed.push((*page, *index));
                }
            }
        }
        for key in freed {
            self.playback.remove(&key);
        }
    }

    pub(super) fn open_exec_cues(&mut self, page: u16, index: u32) {
        self.checkpoint();
        self.exec_editor = Some(ExecEditor { page, index, tab: ExecTab::Cues, cue: None });
    }

    pub(super) fn open_exec_editor(&mut self, page: u16, index: u32, cue: Option<u32>) {
        self.checkpoint();
        let cue_index = cue.and_then(|number| match self.executor(page, index).assignment {
            Assignment::Sequence(id) => self.show.sequences.get(&id).and_then(|s| s.cue_index(number)),
            _ => None,
        });
        if let Some(number) = cue
            && cue_index.is_none()
        {
            self.message = Err(format!("Exec {page}.{index} has no cue {number}"));
        }
        let tab = if cue.is_some() { ExecTab::Cues } else { ExecTab::Actions };
        self.exec_editor = Some(ExecEditor { page, index, tab, cue: cue_index });
    }

    pub(super) fn store_choice_dialog(&mut self, ctx: &egui::Context) {
        let Some((page, index)) = self.store_choice else { return };
        let mut choice = None;
        let modal = egui::Modal::new(Id::unique("store-choice")).show(ctx, |ui| {
            ui.set_width(460.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("Exec {page}.{index} already has cues")).size(18.0).strong());
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if super::close_x(ui) {
                        choice = Some("Cancel");
                    }
                });
            });
            ui.label(RichText::new("Merge adds the programmer to the current cue, Overwrite replaces it, Add Cue makes a new cue after the last one.").color(DIM()));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                for option in ["Merge", "Overwrite", "Add Cue"] {
                    if ui.add(egui::Button::new(RichText::new(option).size(16.0).color(TEXT())).fill(RED).min_size(vec2(130.0, 52.0))).clicked() {
                        choice = Some(option);
                    }
                }
            });
            if big_button(ui, "Cancel", vec2(130.0, 48.0)).clicked() {
                choice = Some("Cancel");
            }
        });
        let choice = choice.or(modal.should_close().then_some("Cancel"));
        let Some(choice) = choice else { return };
        self.store_choice = None;
        self.function = None;
        if choice == "Cancel" {
            return;
        }
        let values = self.programmer_or_selection();
        let common = (!self.show.universal.is_empty()).then(|| self.show.universal.clone());
        let effects = self.programmer_effects();
        let Assignment::Sequence(id) = self.executor(page, index).assignment else { return };
        let state = self.exec_state(page, index);
        let removals = self.show.removals();
        let Some(sequence) = self.show.sequences.get_mut(&id) else { return };
        let current = if state.active { state.cue.min(sequence.cues.len() - 1) } else { sequence.cues.len() - 1 };
        self.message = Ok(match choice {
            "Merge" => {
                for (fixture, value) in values {
                    sequence.cues[current].values.entry(fixture).or_default().merge(&value);
                }
                sequence.cues[current].effects.extend(effects);
                if let Some(common) = &common {
                    sequence.cues[current].common.get_or_insert_with(Default::default).merge(common);
                }
                for (fixture, channel) in removals {
                    if let Some(values) = sequence.cues[current].values.get_mut(&fixture) {
                        values.clear(channel);
                    }
                }
                sequence.cues[current].values.retain(|_, v| !v.is_empty());
                format!("Merged into Cue {}", sequence.cues[current].number)
            }
            "Overwrite" => {
                sequence.cues[current].values = values;
                sequence.cues[current].effects = effects;
                sequence.cues[current].common = common;
                format!("Cue {} overwritten", sequence.cues[current].number)
            }
            _ => match sequence.add_cue(values) {
                Some(number) => {
                    let cue = sequence.cues.last_mut().unwrap();
                    cue.effects = effects;
                    cue.common = common;
                    format!("Cue {number} added to Exec {page}.{index}")
                }
                None => "This executor already has the most cues it can hold".into(),
            },
        });
    }

    pub(super) fn exec_editor_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut editor) = self.exec_editor else { return };
        let (page, index) = (editor.page, editor.index);
        let mut executor = self.executor(page, index);
        let fader = self.exec_is_fader(index);
        let mut close = false;
        let mut open_entry = None;
        let mut sequence = match executor.assignment {
            Assignment::Sequence(id) => self.show.sequences.get(&id).cloned(),
            _ => None,
        };
        let title = self.exec_name(page, index);
        let modal = egui::Modal::new(Id::unique("exec-editor")).show(ctx, |ui| super::steady(ui, "exec-editor", |ui| {
            ui.set_width(760.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("Exec {page}.{index}")).size(20.0).strong());
                ui.label(RichText::new(if title.is_empty() { "Empty".to_string() } else { title.clone() }).size(16.0).color(GREEN));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let response = ui.add(egui::Button::new(RichText::new("X").size(18.0).strong().color(crate::theme::TEXT())).fill(crate::theme::RED).min_size(vec2(48.0, 44.0)));
                    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Close"));
                    close = response.clicked();
                    if matches!(editor.tab, ExecTab::Actions | ExecTab::Priority) {
                        if big_button(ui, "Load from Default", vec2(150.0, 44.0)).clicked() {
                            let default = self.default_executor(fader);
                            executor.actions = default.actions;
                            executor.mode = default.mode;
                            executor.priority = default.priority;
                            self.message = Ok("Default options loaded".into());
                        }
                        if big_button(ui, "Save to Default", vec2(140.0, 44.0)).clicked() {
                            let template = Executor { assignment: Assignment::Empty, ..executor.clone() };
                            if fader {
                                self.show.exec_defaults.fader = Some(template);
                            } else {
                                self.show.exec_defaults.button = Some(template);
                            }
                            self.message = Ok(format!("These options are the default for new {} executors", if fader { "fader" } else { "button" }));
                        }
                    }
                    if executor.assignment != Assignment::Empty && big_button(ui, "Clear assignment", vec2(170.0, 44.0)).clicked() {
                        executor.assignment = Assignment::Empty;
                    }
                });
            });
            ui.horizontal(|ui| {
                for (tab, name) in [(ExecTab::Actions, "Actions"), (ExecTab::Priority, "Priority"), (ExecTab::Cues, "Cues")] {
                    let response = ui.add(egui::Button::selectable(editor.tab == tab, RichText::new(name).size(16.0)).min_size(vec2(140.0, 48.0)));
                    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Tab {name}")));
                    if response.clicked() {
                        editor.tab = tab;
                    }
                }
            });
            ui.add_space(4.0);
            ui.separator();
            ui.add_space(6.0);
            match editor.tab {
                ExecTab::Actions => exec_actions(ui, &mut executor, fader),
                ExecTab::Priority => {
                    ui.label(RichText::new("Higher layers win over lower ones. The programmer is always High; an active OTP hides it.").color(DIM()));
                    ui.horizontal(|ui| {
                        for priority in Priority::ALL {
                            if ui.add(egui::Button::selectable(executor.priority == priority, RichText::new(priority.name()).size(16.0)).min_size(vec2(120.0, 56.0))).clicked() {
                                executor.priority = priority;
                            }
                        }
                    });
                }
                ExecTab::Cues => match &mut sequence {
                    Some(sequence) => cue_list(ui, sequence, &mut editor, &mut open_entry),
                    None => {
                        ui.label(RichText::new("This executor has no cues. Store the programmer on it to make Cue 1.").color(DIM()));
                    }
                },
            }
        }));
        *self.executor_mut(page, index) = executor;
        if let Some(sequence) = sequence {
            self.show.sequences.insert(sequence.id, sequence);
        }
        if let Some(entry) = open_entry {
            self.entry = Some(entry);
        }
        self.exec_editor = if close || (modal.should_close() && self.entry.is_none()) { None } else { Some(editor) };
    }
}

fn exec_actions(ui: &mut Ui, executor: &mut Executor, fader: bool) {
    // Groups only dim their fixtures and master speeds only set a BPM: no Go, Temp or Rate.
    let choices: &[Action] = match executor.assignment {
        Assignment::Group(_) => &[Action::None, Action::Full, Action::Flash, Action::Black],
        Assignment::MSpeed(_) => &[Action::None, Action::Learn, Action::Rate1],
        _ => &Action::ALL,
    };
    let plain = choices.len() < Action::ALL.len();
    if plain {
        let note = if matches!(executor.assignment, Assignment::Group(_)) {
            "A group fader is the dimmer master of its group. Full pushes the fader up."
        } else {
            "The fader sets the master speed (0 to 240 BPM). Learn taps the tempo."
        };
        ui.label(RichText::new(note).color(DIM()));
        ui.add_space(6.0);
    }
    if fader && !plain {
        ui.horizontal(|ui| {
            ui.label(RichText::new("FADER").monospace().color(DIM()));
            for mode in FaderMode::ALL {
                if ui.add(egui::Button::selectable(executor.mode == mode, RichText::new(mode.name()).size(15.0)).min_size(vec2(150.0, 48.0))).clicked() {
                    executor.mode = mode;
                }
            }
        });
        let note = match executor.mode {
            FaderMode::Crossfade => "At 100% it switches off other executors that use the same fixtures and attributes.",
            FaderMode::Temp => "Shows its values little by little and keeps the others running at 100%.",
        };
        ui.label(RichText::new(note).color(DIM()));
        ui.add_space(6.0);
    }
    let keys: &[(usize, &str)] = if fader { &[(0, "Top 1"), (1, "Top 2"), (2, "Top 3"), (3, "Bottom 1"), (4, "Bottom 2")] } else { &[(0, "Button")] };
    egui::Grid::new("exec-actions").spacing(vec2(12.0, 8.0)).show(ui, |ui| {
        for &(slot, name) in keys {
            let names: Vec<String> = choices.iter().map(|a| a.name().to_string()).collect();
            if let Some(i) = super::hold_combo(ui, name, &names, choices.iter().position(|a| *a == executor.actions[slot]), 140.0) {
                executor.actions[slot] = choices[i];
            }
            ui.end_row();
        }
    });
}

fn cue_list(ui: &mut Ui, sequence: &mut crate::playback::Sequence, editor: &mut ExecEditor, open_entry: &mut Option<Entry>) {
    let id = sequence.id;
    ui.label(RichText::new(format!("{} · {} cues", sequence.name, sequence.cues.len())).color(DIM()));
    let mut remove = None;
    egui::ScrollArea::vertical().max_height(360.0).id_salt("cue-list").show(ui, |ui| {
        egui::Grid::new("cues").striped(true).spacing(vec2(8.0, 6.0)).min_row_height(44.0).show(ui, |ui| {
            for title in ["CUE", "NAME", "RUN", "TIME", "FADE", "DELAY", ""] {
                ui.label(RichText::new(title).monospace().size(11.0).color(DIM()));
            }
            ui.end_row();
            for (position, cue) in sequence.cues.iter_mut().enumerate() {
                let open = editor.cue == Some(position);
                let number = ui.add(egui::Button::selectable(open, RichText::new(cue.number.to_string()).monospace().size(15.0)).min_size(vec2(60.0, 44.0)));
                number.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Cue {}", cue.number)));
                if number.clicked() {
                    editor.cue = if open { None } else { Some(position) };
                }
                if value_button(ui, &cue.name, format!("Cue {} name", cue.number), vec2(150.0, 44.0)).clicked() {
                    *open_entry = Some(Entry::letters(Field::CueName(id, position), format!("Name for cue {}", cue.number), cue.name.clone()));
                }
                if super::setup::choice_button(ui, cue.trigger.name(), format!("Cue {} run", cue.number), vec2(90.0, 44.0)).clicked() {
                    cue.trigger = cue.trigger.next();
                }
                for param in [CueParam::Time, CueParam::Fade, CueParam::Delay] {
                    let value = match param {
                        CueParam::Time => cue.time,
                        CueParam::Fade => cue.fade,
                        CueParam::Delay => cue.delay,
                    };
                    let shown = if param == CueParam::Time && cue.trigger != Trigger::Time { "—".to_string() } else { format!("{value}s") };
                    let field = value_button(ui, shown, format!("Cue {} {}", cue.number, param.name().to_lowercase()), vec2(80.0, 44.0));
                    let steps = super::setup::value_steps(ui, &field);
                    if steps != 0.0 {
                        let slot = match param {
                            CueParam::Time => &mut cue.time,
                            CueParam::Fade => &mut cue.fade,
                            CueParam::Delay => &mut cue.delay,
                        };
                        *slot = ((*slot + steps * 0.1).max(0.0) * 10.0).round() / 10.0;
                    }
                    if field.clicked() {
                        *open_entry = Some(Entry::numbers(Field::CueValue(id, position, param), format!("{} for cue {} (seconds)", param.name(), cue.number), value.to_string()));
                    }
                }
                if ui.add(egui::Button::new(RichText::new("Delete").color(ERROR)).min_size(vec2(80.0, 44.0))).clicked() {
                    remove = Some(position);
                }
                ui.end_row();
            }
        });
    });
    if let Some(position) = remove {
        sequence.cues.remove(position);
        editor.cue = None;
    }
    if let Some(cue) = editor.cue.and_then(|p| sequence.cues.get(p)) {
        ui.separator();
        ui.label(RichText::new(format!("Cue {} values", cue.number)).strong());
        if let Some(common) = &cue.common {
            ui.label(RichText::new(format!("Universal: {}", common.summary())).monospace().color(DIM()));
        }
        for (fixture, values) in &cue.values {
            ui.label(RichText::new(format!("Fixture {fixture}: {}", values.summary())).monospace().color(DIM()));
        }
    }
}
