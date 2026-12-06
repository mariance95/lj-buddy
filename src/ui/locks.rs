use egui::{Align2, Color32, FontId, Id, Pos2, Rect, Sense, Shape, Stroke, pos2, vec2};

use super::Console;
use super::programmer::Function;
use super::setup::{Entry, Field};
use crate::command::{LockTarget, LockVerb, Number, PoolWord};
use crate::screens::PoolKind;
use crate::show::Attribute;

pub(super) fn pool_key(kind: PoolKind) -> String {
    match kind {
        PoolKind::Preset(attribute) => format!("preset{}", attribute.index()),
        PoolKind::Groups => "groups".into(),
        PoolKind::Effects => "effects".into(),
        PoolKind::Pages => "pages".into(),
        PoolKind::Sequences => "sequences".into(),
        PoolKind::Views => "views".into(),
        PoolKind::Stages => "stages".into(),
        PoolKind::Actions => "actions".into(),
        PoolKind::Icons => "icons".into(),
        PoolKind::Filters => "filters".into(),
        PoolKind::Worlds => "worlds".into(),
        PoolKind::Tricks => "tricks".into(),
        PoolKind::Timers => "timers".into(),
        PoolKind::Agenda => "agenda".into(),
        PoolKind::Profiles => "profiles".into(),
        PoolKind::Images => "images".into(),
        PoolKind::Gels => "gels".into(),
        PoolKind::Timecode => "timecode".into(),
    }
}

pub(super) fn lock_icon(painter: &egui::Painter, center: Pos2, size: f32, colour: Color32) {
    let body = Rect::from_center_size(center + vec2(0.0, size * 0.18), vec2(size * 0.8, size * 0.6));
    let radius = size * 0.25;
    let top = pos2(center.x, body.top());
    let shackle: Vec<Pos2> = (0..=12)
        .map(|i| {
            let angle = std::f32::consts::PI * i as f32 / 12.0;
            pos2(top.x - radius * angle.cos(), top.y - radius * angle.sin())
        })
        .collect();
    painter.add(Shape::line(shackle, Stroke::new((size * 0.12).max(1.5), colour)));
    painter.rect_filled(body, size * 0.1, colour);
}

pub(super) const LOCK: Color32 = Color32::from_rgb(255, 196, 64);

impl Console {
    pub(super) fn locked(&self, key: &str) -> bool {
        self.show.locks.contains_key("global") || self.show.locks.contains_key(key)
    }

    pub(super) fn global_locked(&self) -> bool {
        self.show.locks.contains_key("global")
    }

    pub(super) fn pool_locked(&self, kind: PoolKind) -> bool {
        self.locked(&pool_key(kind))
    }

    pub(super) fn slot_locked(&self, kind: PoolKind, number: u16) -> bool {
        let pool = pool_key(kind);
        self.locked(&pool) || self.locked(&format!("{pool}/{number}"))
    }

    pub(super) fn screen_locked(&self, index: usize) -> bool {
        self.locked("screens") || self.locked(&format!("screen/{}.{}", self.page, index + 1))
    }

    pub(super) fn exec_locked(&self, page: u16, index: u32) -> bool {
        self.locked("executors") || self.locked(&format!("exec/{page}.{index}"))
    }

    pub(super) fn sheets_locked(&self) -> bool {
        self.locked("sheets")
    }

    pub(super) fn view_locked(&self, number: Option<u16>) -> bool {
        number.map_or(self.pool_locked(PoolKind::Views), |n| self.slot_locked(PoolKind::Views, n))
    }

    pub(super) fn refuse(&mut self, locked: bool, what: impl Into<String>) -> bool {
        if locked {
            self.message = Err(format!("{} is locked", what.into()));
        }
        locked
    }

    fn last_number(&self, kind: PoolKind) -> u32 {
        match kind {
            PoolKind::Preset(attribute) => self.show.pool(attribute).presets.keys().max().copied().unwrap_or(1) as u32,
            PoolKind::Effects => self.show.effects.iter().map(|e| e.id).filter(|id| *id != crate::show::DRAFT).max().unwrap_or(1),
            PoolKind::Groups => self.show.pool_groups.keys().max().copied().unwrap_or(1),
            PoolKind::Views => self.show.views.keys().max().copied().unwrap_or(1) as u32,
            PoolKind::Stages => self.show.stages.keys().max().copied().unwrap_or(1) as u32,
            PoolKind::Actions => self.show.actions.keys().max().copied().unwrap_or(1) as u32,
            PoolKind::Icons => self.show.icons.keys().max().copied().unwrap_or(1) as u32,
            _ => 1,
        }
    }

    pub(super) fn lock_keys(&self, target: &LockTarget) -> Result<Vec<String>, String> {
        let page_of = |n: Number| match n {
            (page, Some(index)) => (page as u16, index),
            (index, None) => (self.page, index),
        };
        Ok(match target {
            LockTarget::Global => vec!["global".into()],
            LockTarget::Sheets => vec!["sheets".into()],
            LockTarget::Execs(None) => vec!["executors".into()],
            LockTarget::Execs(Some(number)) => {
                let (page, index) = page_of(*number);
                vec![format!("exec/{page}.{index}")]
            }
            LockTarget::Screens { from: None, .. } => vec!["screens".into()],
            LockTarget::Screens { from: Some(from), to, thru } => {
                let (page, start) = page_of(*from);
                let end = match (thru, to) {
                    (true, Some(to)) => page_of(*to).1,
                    (true, None) => self.screen_count(page).max(super::SCREEN_COUNT) as u32,
                    _ => start,
                };
                (start.min(end)..=start.max(end)).map(|n| format!("screen/{page}.{n}")).collect()
            }
            LockTarget::Pool { kind: PoolWord::Preset, from, to, thru } => {
                let pool = |n: u32| Attribute::from_index(n as u8).map(|a| pool_key(PoolKind::Preset(a))).ok_or(format!("There is no preset type {n}"));
                match (from, thru) {
                    (None, _) => Attribute::ALL.iter().map(|a| pool_key(PoolKind::Preset(*a))).collect(),
                    (Some((a, None)), false) => vec![pool(*a)?],
                    (Some((a, None)), true) => {
                        let end = to.map_or(Attribute::ALL.len() as u32, |t| t.0);
                        (*a..=end).map(pool).collect::<Result<_, _>>()?
                    }
                    (Some((a, Some(b))), false) => vec![format!("{}/{b}", pool(*a)?)],
                    (Some((a, Some(b))), true) => {
                        let key = pool(*a)?;
                        let attribute = Attribute::from_index(*a as u8).unwrap();
                        let end = to.map_or(self.last_number(PoolKind::Preset(attribute)), |(x, y)| y.unwrap_or(x));
                        (*b.min(&end)..=*b.max(&end)).map(|n| format!("{key}/{n}")).collect()
                    }
                }
            }
            LockTarget::Pool { kind, from, to, thru } => {
                let kind = match kind {
                    PoolWord::Effect => PoolKind::Effects,
                    PoolWord::Group => PoolKind::Groups,
                    PoolWord::View => PoolKind::Views,
                    _ => PoolKind::Actions,
                };
                let key = pool_key(kind);
                match from {
                    None => vec![key],
                    Some((start, _)) => {
                        let end = if *thru { to.map_or(self.last_number(kind), |t| t.0) } else { *start };
                        (*start.min(&end)..=*start.max(&end)).map(|n| format!("{key}/{n}")).collect()
                    }
                }
            }
        })
    }

    pub(super) fn run_lock(&mut self, verb: LockVerb, keys: Vec<String>) -> Result<String, String> {
        match verb {
            LockVerb::Lock => {
                for key in &keys {
                    self.show.locks.entry(key.clone()).or_insert(None);
                }
                Ok(format!("Locked {}", describe(&keys)))
            }
            LockVerb::LockPass => {
                self.lock_pending = keys;
                self.entry = Some(Entry::password(Field::LockPassword, "Password for the lock (empty = show password)"));
                Ok("Type the password for the lock".into())
            }
            LockVerb::Unlock => {
                let locked: Vec<String> = keys.into_iter().filter(|k| self.show.locks.contains_key(k)).collect();
                if locked.is_empty() {
                    return Err("Nothing is locked there".into());
                }
                let (free, guarded): (Vec<String>, Vec<String>) = locked.into_iter().partition(|k| self.show.locks.get(k).is_some_and(Option::is_none));
                for key in &free {
                    self.show.locks.remove(key);
                }
                if !guarded.is_empty() {
                    self.ask_unlock(guarded);
                    return Ok("Type the password to unlock".into());
                }
                Ok(format!("Unlocked {}", describe(&free)))
            }
        }
    }

    pub(super) fn ask_unlock(&mut self, keys: Vec<String>) {
        self.lock_pending = keys;
        self.entry = Some(Entry::password(Field::UnlockPassword, "Password to unlock"));
    }

    pub(super) fn lock_with_password(&mut self, keys: &[String], password: String) {
        let password = if password.is_empty() { self.show.master_password.clone() } else { password };
        for key in keys {
            self.show.locks.insert(key.clone(), Some(password.clone()));
        }
        self.message = Ok(format!("Locked {} with a password", describe(keys)));
    }

    pub(super) fn unlock_with_password(&mut self, keys: &[String], password: String) -> Result<(), String> {
        let master = password == self.show.master_password;
        let mut done = Vec::new();
        for key in keys {
            if let Some(Some(stored)) = self.show.locks.get(key)
                && (master || *stored == password)
            {
                done.push(key.clone());
            }
        }
        if done.is_empty() {
            return Err("Wrong password".into());
        }
        for key in &done {
            self.show.locks.remove(key);
        }
        self.message = Ok(format!("Unlocked {}", describe(&done)));
        Ok(())
    }

    pub(super) fn lock_function(&self) -> Option<LockVerb> {
        match self.function {
            Some(Function::Lock) => Some(LockVerb::Lock),
            Some(Function::Unlock) => Some(LockVerb::Unlock),
            Some(Function::LockPass) => Some(LockVerb::LockPass),
            _ => None,
        }
    }

    pub(super) fn lock_tap(&mut self, keys: Vec<String>) -> bool {
        let Some(verb) = self.lock_function() else { return false };
        self.function = None;
        self.line.clear();
        self.message = self.run_lock(verb, keys);
        true
    }

    pub(super) fn global_lock_overlay(&mut self, ctx: &egui::Context) {
        if !self.global_locked() || self.entry.is_some() {
            return;
        }
        let screen = ctx.content_rect();
        let area = Rect::from_min_max(screen.min, pos2(screen.right(), screen.bottom() - 42.0));
        let layer = egui::Area::new(Id::unique("global-lock")).order(egui::Order::Foreground).fixed_pos(area.min).show(ctx, |ui| {
            let (rect, response) = ui.allocate_exact_size(area.size(), Sense::click_and_drag());
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Global lock"));
            let painter = ui.painter();
            painter.rect_filled(rect, crate::theme::round(0.0), Color32::from_black_alpha(215));
            lock_icon(painter, rect.center() - vec2(0.0, 30.0), 120.0, LOCK);
            painter.text(rect.center() + vec2(0.0, 60.0), Align2::CENTER_CENTER, "LOCKED", FontId::monospace(22.0), LOCK);
            if response.clicked() && self.show.locks.get("global").is_some_and(Option::is_some) {
                self.ask_unlock(vec!["global".into()]);
            }
        });
        ctx.move_to_top(layer.response.layer_id);
    }

    pub(super) fn park(&mut self, on: bool, ids: Vec<u32>) -> Result<String, String> {
        if ids.is_empty() {
            return Err(format!("{}: select fixtures or type them, like Park 1 Thru 4", if on { "Park" } else { "Unpark" }));
        }
        if on {
            let looks = self.live(self.now);
            let mut count = 0;
            for look in looks.into_iter().filter(|l| ids.contains(&l.id)) {
                self.show.parked.insert(look.id, look);
                count += 1;
            }
            Ok(format!("{count} fixtures parked"))
        } else {
            let count = ids.iter().filter(|id| self.show.parked.remove(id).is_some()).count();
            if count == 0 { Err("Those fixtures are not parked".into()) } else { Ok(format!("{count} fixtures unparked")) }
        }
    }

    pub(super) fn delete_selection(&mut self) -> Result<String, String> {
        let ids = self.show.selection.clone();
        if ids.is_empty() {
            return Err("Select fixtures first".into());
        }
        let Some(number) = self.current_view() else { return Err("There is no layout view yet".into()) };
        if self.refuse(self.view_locked(Some(number)), format!("View {number}")) {
            return Err(format!("View {number} is locked"));
        }
        self.checkpoint();
        let view = self.show.views.get_mut(&number).unwrap();
        for id in &ids {
            view.fixtures.remove(id);
        }
        Ok(format!("{} fixtures taken out of View {number}", ids.len()))
    }

    pub(super) fn clear_screens(&mut self, from: Option<Number>, to: Option<Number>, thru: bool) -> Result<String, String> {
        let page_of = |n: Number| match n {
            (page, Some(index)) => (page as u16, index as usize),
            (index, None) => (self.page, index as usize),
        };
        let mut targets: Vec<(u16, usize)> = Vec::new();
        match from {
            None => {
                for page in self.pages.keys().copied().chain(std::iter::once(self.page)) {
                    targets.extend((1..=self.screen_count(page)).map(|n| (page, n)));
                }
            }
            Some(from) => {
                let (page, start) = page_of(from);
                let end = match (thru, to) {
                    (true, Some(to)) => page_of(to).1,
                    (true, None) => self.screen_count(page).max(super::SCREEN_COUNT),
                    _ => start,
                };
                targets.extend((start.min(end)..=start.max(end)).map(|n| (page, n)));
            }
        }
        targets.sort();
        targets.dedup();
        targets.retain(|(_, n)| (1..=crate::screens::SCREEN_MAX).contains(n));
        if targets.iter().any(|(page, n)| self.locked("screens") || self.locked(&format!("screen/{page}.{n}"))) {
            return Err("A locked screen is in that range".into());
        }
        self.checkpoint();
        let device = self.device;
        for (page, n) in &targets {
            if *page == self.page || self.pages.get(page).is_some_and(|p| p.screens_for(device).len() >= *n) {
                self.stored_screen_mut(*page, n - 1).panels.clear();
            }
        }
        self.drag = None;
        self.group_edit = None;
        Ok(match targets.as_slice() {
            [(page, n)] => format!("Screen {page}.{n} cleared"),
            _ => format!("{} screens cleared", targets.len()),
        })
    }
}

fn describe(keys: &[String]) -> String {
    match keys {
        [one] => one.replace('/', " "),
        _ => format!("{} items", keys.len()),
    }
}
