use std::fmt;

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Level {
    Value(f32),
    Preset(u8, u16),
}

#[derive(Debug, PartialEq, Default)]
pub struct Command {
    pub selection: Option<Vec<u32>>,
    pub level: Option<Level>,
    pub page: Option<u16>,
    pub edit: Option<EditExec>,
    pub store: Option<StoreTarget>,
    pub action: Option<Action>,
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Objects {
    Presets { pool: Option<u8>, from: u16, to: Option<u16> },
    Effects { from: u32, to: Option<u32>, layer: Option<u8> },
    Groups { from: u32, to: Option<u32> },
}

#[derive(Debug, PartialEq, Clone)]
pub enum Param {
    Form(u32),
    Range(String, f32, f32),
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum LockVerb {
    Lock,
    Unlock,
    LockPass,
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum PoolWord {
    Preset,
    Effect,
    Group,
    View,
    Action,
}

pub type Number = (u32, Option<u32>);

#[derive(Debug, PartialEq, Clone)]
pub enum IconTarget {
    Fixtures(Vec<u32>),
    Pool(LockTarget),
}

#[derive(Debug, PartialEq, Clone)]
pub enum LockTarget {
    Global,
    Screens { from: Option<Number>, to: Option<Number>, thru: bool },
    Pool { kind: PoolWord, from: Option<Number>, to: Option<Number>, thru: bool },
    Execs(Option<Number>),
    Sheets,
}

#[derive(Debug, PartialEq, Clone)]
pub enum Action {
    ClearScreens { from: Option<Number>, to: Option<Number>, thru: bool },
    CopyScreen { from: Number, to: Number, moving: bool },
    LabelScreen(Number, Option<String>),
    /// Style Screen x.x opens the drawing (true); Delete Style Screen x.x removes it (false).
    ScreenStyle(Number, bool),
    DeleteSelection,
    Lock(LockVerb, LockTarget),
    Park(bool, Vec<u32>),
    Delete(Objects),
    Copy(Objects, Objects),
    Move(Objects, Objects),
    CopyStyle(Objects, Objects),
    Label(Objects, Option<String>),
    Style(Objects),
    Edit(Objects),
    EditEffect { effect: u32, layer: u8, params: Vec<Param> },
    Store(Objects),
    Assign(Objects, Option<u16>, u32),
    /// Assign MSpeed n At Exec p.e: the executor's fader sets master speed n.
    AssignMaster(u8, Option<u16>, u32),
    AssignView(Vec<u32>, u16),
    /// Assign Preset 4.1 Thru 4.8 (no executor): the objects wait for a tap on a 2D view.
    AssignLayout(Objects),
    /// Assign Icon n Fixture… / Group… / Preset… : what shows icon n.
    AssignIcon(u16, IconTarget),
    Run(Objects),
    Switch(bool, Option<Objects>, Option<(Option<u16>, u32)>),
    Attribute { feature: u8, index: u8, values: Vec<f32> },
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum StoreTarget {
    Pending,
    Group(u32),
    Exec(Option<u16>, u32),
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub struct EditExec {
    pub page: Option<u16>,
    pub exec: u32,
    pub cue: Option<u32>,
}

#[derive(Debug, PartialEq)]
pub enum Error {
    Empty,
    ExpectedNumber(String),
    Unexpected(String),
    LevelOutOfRange,
    BadPreset,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Empty => write!(f, "Nothing to do"),
            Error::ExpectedNumber(after) => write!(f, "Expected a number after {after}"),
            Error::Unexpected(word) => write!(f, "Unexpected \"{word}\""),
            Error::LevelOutOfRange => write!(f, "Level must be between 0 and 100"),
            Error::BadPreset => write!(f, "Preset needs type.number, like Preset 4.1"),
        }
    }
}

#[derive(Debug, PartialEq, Clone, Copy)]
enum Word<'a> {
    Fixture,
    Group,
    Preset,
    Page,
    Edit,
    Exec,
    Cue,
    Store,
    Delete,
    Copy,
    Move,
    Label,
    Style,
    Assign,
    On,
    Off,
    Effect,
    Attribute,
    Thru,
    At,
    Full,
    Out,
    Plus,
    Minus,
    Screen,
    Selection,
    Park,
    Unpark,
    Lock,
    Unlock,
    LockPass,
    Global,
    View,
    Macro,
    Sheet,
    MSpeed,
    Icon,
    Number(&'a str),
    Other(&'a str),
}

fn word(text: &str) -> Word<'_> {
    match text.to_ascii_lowercase().as_str() {
        "fixture" | "fix" | "f" => Word::Fixture,
        "group" | "g" => Word::Group,
        "preset" | "p" => Word::Preset,
        "page" => Word::Page,
        "edit" => Word::Edit,
        "exec" | "executor" => Word::Exec,
        "cue" => Word::Cue,
        "store" => Word::Store,
        "delete" | "del" => Word::Delete,
        "copy" => Word::Copy,
        "move" => Word::Move,
        "label" => Word::Label,
        "style" => Word::Style,
        "assign" => Word::Assign,
        "on" => Word::On,
        "off" => Word::Off,
        "fx" | "effect" | "effects" => Word::Effect,
        "att" | "attribute" | "attr" => Word::Attribute,
        "thru" | "t" => Word::Thru,
        "at" | "@" => Word::At,
        "full" => Word::Full,
        "out" => Word::Out,
        "screen" => Word::Screen,
        "selection" | "sel" => Word::Selection,
        "park" => Word::Park,
        "unpark" => Word::Unpark,
        "lock" => Word::Lock,
        "unlock" => Word::Unlock,
        "lockpass" => Word::LockPass,
        "global" => Word::Global,
        "view" | "views" => Word::View,
        "action" | "actions" | "macro" => Word::Macro,
        "sheet" | "sheets" => Word::Sheet,
        "mspeed" | "masterspeed" | "ms" => Word::MSpeed,
        "icon" | "icons" => Word::Icon,
        "+" => Word::Plus,
        "-" => Word::Minus,
        _ if text.parse::<f32>().is_ok() => Word::Number(text),
        _ => Word::Other(text),
    }
}

struct Parser<'a, 'g> {
    words: Vec<Word<'a>>,
    index: usize,
    groups: &'g dyn Fn(u32) -> Vec<u32>,
    fixtures: &'g [u32],
    selected: &'g [u32],
}

fn split_number(text: &str) -> Result<(u32, Option<u32>), Error> {
    let bad = || Error::Unexpected(text.into());
    match text.split_once('.') {
        Some((a, b)) => Ok((a.parse().map_err(|_| bad())?, Some(b.parse().map_err(|_| bad())?))),
        None => Ok((text.parse().map_err(|_| bad())?, None)),
    }
}

fn values(text: &str) -> Result<Vec<f32>, Error> {
    let values: Vec<f32> = text.split('/').map(|v| v.parse::<f32>().map_err(|_| Error::Unexpected(text.into()))).collect::<Result<_, _>>()?;
    if values.iter().any(|v| !(0.0..=100.0).contains(v)) {
        return Err(Error::LevelOutOfRange);
    }
    Ok(values.into_iter().map(|v| v / 100.0).collect())
}

impl<'a> Parser<'a, '_> {
    fn peek(&self) -> Option<Word<'a>> {
        self.words.get(self.index).copied()
    }

    fn next(&mut self) -> Option<Word<'a>> {
        let next = self.peek();
        self.index += 1;
        next
    }

    fn id(&mut self, after: &str) -> Result<u32, Error> {
        match self.next() {
            Some(Word::Number(text)) => text.parse().map_err(|_| Error::Unexpected(text.into())),
            _ => Err(Error::ExpectedNumber(after.into())),
        }
    }

    fn open_number(&mut self) -> Option<&'a str> {
        match self.peek() {
            Some(Word::Number(text)) => {
                self.next();
                Some(text)
            }
            _ => None,
        }
    }

    fn objects(&mut self) -> Result<Objects, Error> {
        let kind = self.next();
        let start = self.open_number();
        let thru = self.peek() == Some(Word::Thru);
        if thru {
            self.next();
        }
        let end = if thru { self.open_number() } else { None };
        if start.is_none() && !thru {
            return Err(Error::ExpectedNumber(kind.map_or("", |k| match k {
                Word::Preset => "Preset",
                Word::Effect => "Fx",
                _ => "Group",
            }).into()));
        }
        match kind {
            Some(Word::Preset) => {
                let (pool, from) = match start {
                    Some(text) => {
                        let (pool, slot) = split_number(text)?;
                        (Some(u8::try_from(pool).map_err(|_| Error::BadPreset)?), slot.unwrap_or(0) as u16)
                    }
                    None => (None, 0),
                };
                if !thru && from == 0 {
                    return Err(Error::BadPreset);
                }
                let to = match end {
                    Some(text) => Some(split_number(text)?.1.unwrap_or(split_number(text)?.0) as u16),
                    None if thru => None,
                    None => Some(from),
                };
                Ok(Objects::Presets { pool, from, to })
            }
            Some(Word::Effect) => {
                let (from, layer) = match start {
                    Some(text) => split_number(text)?,
                    None => (0, None),
                };
                let to = match end {
                    Some(text) => Some(split_number(text)?.0),
                    None if thru => None,
                    None => Some(from),
                };
                Ok(Objects::Effects { from, to, layer: layer.map(|l| l as u8) })
            }
            Some(Word::Group) => {
                let from = match start {
                    Some(text) => split_number(text)?.0,
                    None => 0,
                };
                let to = match end {
                    Some(text) => Some(split_number(text)?.0),
                    None if thru => None,
                    None => Some(from),
                };
                Ok(Objects::Groups { from, to })
            }
            Some(other) => Err(unexpected(other)),
            None => Err(Error::Empty),
        }
    }

    /// [At] Exec page.exec or Exec exec.
    fn at_exec(&mut self) -> Result<(Option<u16>, u32), Error> {
        if self.peek() == Some(Word::At) {
            self.next();
        }
        if self.next() != Some(Word::Exec) {
            return Err(Error::ExpectedNumber("Exec".into()));
        }
        let Some(Word::Number(text)) = self.next() else { return Err(Error::ExpectedNumber("Exec".into())) };
        let (a, b) = split_number(text)?;
        Ok(match b {
            Some(exec) => (Some(a as u16), exec),
            None => (None, a),
        })
    }

    fn screen(&mut self) -> Result<Number, Error> {
        match self.next() {
            Some(Word::Number(text)) => split_number(text),
            _ => Err(Error::ExpectedNumber("Screen".into())),
        }
    }

    fn numbers(&mut self) -> Result<(Option<Number>, Option<Number>, bool), Error> {
        let from = self.open_number().map(split_number).transpose()?;
        let thru = self.peek() == Some(Word::Thru);
        if thru {
            self.next();
        }
        let to = if thru { self.open_number().map(split_number).transpose()? } else { None };
        Ok((from, to, thru))
    }

    fn lock_target(&mut self) -> Result<LockTarget, Error> {
        let kind = match self.next() {
            Some(Word::Global) => return Ok(LockTarget::Global),
            Some(Word::Sheet) => return Ok(LockTarget::Sheets),
            Some(Word::Screen) => {
                let (from, to, thru) = self.numbers()?;
                return Ok(LockTarget::Screens { from, to, thru: thru || from.is_none() });
            }
            Some(Word::Exec) => return Ok(LockTarget::Execs(self.open_number().map(split_number).transpose()?)),
            Some(Word::Preset) => PoolWord::Preset,
            Some(Word::Effect) => PoolWord::Effect,
            Some(Word::Group) => PoolWord::Group,
            Some(Word::View) => PoolWord::View,
            Some(Word::Macro) => PoolWord::Action,
            Some(other) => return Err(unexpected(other)),
            None => return Err(Error::ExpectedNumber("Lock".into())),
        };
        let (from, to, thru) = self.numbers()?;
        Ok(LockTarget::Pool { kind, from, to, thru })
    }

    fn range(&mut self) -> Result<Vec<u32>, Error> {
        if self.peek() == Some(Word::Selection) {
            self.next();
            return Ok(self.selected.to_vec());
        }
        let group = self.peek() == Some(Word::Group);
        if matches!(self.peek(), Some(Word::Group | Word::Fixture)) {
            self.next();
        }
        if !group && self.peek() == Some(Word::Thru) {
            self.next();
            let end = self.open_number().map(|t| t.parse::<u32>().map_err(|_| Error::Unexpected(t.into()))).transpose()?;
            return Ok(self.fixtures.iter().copied().filter(|id| end.is_none_or(|e| *id <= e)).collect());
        }
        let start = self.id(if group { "Group" } else { "Fixture" })?;
        let numbers: Vec<u32> = if self.peek() == Some(Word::Thru) {
            self.next();
            match self.open_number() {
                Some(text) => {
                    let end: u32 = text.parse().map_err(|_| Error::Unexpected(text.into()))?;
                    if start <= end { (start..=end).collect() } else { (end..=start).rev().collect() }
                }
                None if group => return Err(Error::ExpectedNumber("Thru".into())),
                None => self.fixtures.iter().copied().filter(|id| *id >= start).collect(),
            }
        } else {
            vec![start]
        };
        if !group {
            return Ok(numbers);
        }
        let mut ids = Vec::new();
        for number in numbers {
            for id in (self.groups)(number) {
                if !ids.contains(&id) {
                    ids.push(id);
                }
            }
        }
        Ok(ids)
    }

    fn selection(&mut self) -> Result<Vec<u32>, Error> {
        let mut ids = self.range()?;
        loop {
            match self.peek() {
                Some(Word::Plus) => {
                    self.next();
                    for id in self.range()? {
                        if !ids.contains(&id) {
                            ids.push(id);
                        }
                    }
                }
                Some(Word::Minus) => {
                    self.next();
                    let removed = self.range()?;
                    ids.retain(|id| !removed.contains(id));
                }
                _ => return Ok(ids),
            }
        }
    }

    fn preset(&mut self) -> Result<Level, Error> {
        let Some(Word::Number(text)) = self.next() else { return Err(Error::BadPreset) };
        let (kind, number) = text.split_once('.').ok_or(Error::BadPreset)?;
        let kind: u8 = kind.parse().map_err(|_| Error::BadPreset)?;
        let number: u16 = number.parse().map_err(|_| Error::BadPreset)?;
        if number == 0 {
            return Err(Error::BadPreset);
        }
        Ok(Level::Preset(kind, number))
    }

    fn level(&mut self) -> Result<Option<Level>, Error> {
        match self.next() {
            None => Ok(None),
            Some(Word::Full) => Ok(Some(Level::Value(1.0))),
            Some(Word::Out) => Ok(Some(Level::Value(0.0))),
            Some(Word::Preset) => self.preset().map(Some),
            Some(Word::At) => match self.next() {
                Some(Word::Full) => Ok(Some(Level::Value(1.0))),
                Some(Word::Out) => Ok(Some(Level::Value(0.0))),
                Some(Word::Preset) => self.preset().map(Some),
                Some(Word::Number(text)) => {
                    let value: f32 = text.parse().map_err(|_| Error::Unexpected(text.into()))?;
                    if (0.0..=100.0).contains(&value) { Ok(Some(Level::Value(value / 100.0))) } else { Err(Error::LevelOutOfRange) }
                }
                _ => Err(Error::ExpectedNumber("At".into())),
            },
            Some(other) => Err(unexpected(other)),
        }
    }
}

fn unexpected(word: Word<'_>) -> Error {
    let text = match word {
        Word::Number(text) | Word::Other(text) => text,
        Word::Fixture => "Fixture",
        Word::Icon => "Icon",
        Word::Group => "Group",
        Word::Preset => "Preset",
        Word::Page => "Page",
        Word::Edit => "Edit",
        Word::Exec => "Exec",
        Word::Cue => "Cue",
        Word::Store => "Store",
        Word::Delete => "Delete",
        Word::Copy => "Copy",
        Word::Move => "Move",
        Word::Label => "Label",
        Word::Style => "Style",
        Word::Assign => "Assign",
        Word::On => "On",
        Word::Off => "Off",
        Word::Effect => "Fx",
        Word::Attribute => "Att",
        Word::Thru => "Thru",
        Word::At => "At",
        Word::Full => "Full",
        Word::Out => "Out",
        Word::Plus => "+",
        Word::Minus => "-",
        Word::Screen => "Screen",
        Word::Selection => "Selection",
        Word::Park => "Park",
        Word::Unpark => "Unpark",
        Word::Lock => "Lock",
        Word::Unlock => "Unlock",
        Word::LockPass => "LockPass",
        Word::Global => "Global",
        Word::View => "View",
        Word::Macro => "Action",
        Word::Sheet => "Sheet",
        Word::MSpeed => "MSpeed",
    };
    Error::Unexpected(text.into())
}

fn object_command(parser: &mut Parser<'_, '_>, input: &str) -> Result<Option<Action>, Error> {
    let verb = parser.peek();
    let target = |parser: &Parser<'_, '_>, at: usize| matches!(parser.words.get(at), Some(Word::Preset | Word::Effect | Word::Group));
    let screen_at = |parser: &Parser<'_, '_>, at: usize| parser.words.get(at) == Some(&Word::Screen);
    let action = match verb {
        Some(Word::Copy | Word::Move) if screen_at(parser, 1) => {
            parser.next();
            parser.next();
            let from = parser.screen()?;
            if parser.next() != Some(Word::At) {
                return Err(Error::ExpectedNumber("At".into()));
            }
            if parser.peek() == Some(Word::Screen) {
                parser.next();
            }
            let to = parser.screen()?;
            Action::CopyScreen { from, to, moving: verb == Some(Word::Move) }
        }
        Some(Word::Label) if screen_at(parser, 1) => {
            parser.next();
            parser.next();
            let number = parser.screen()?;
            let words: Vec<&str> = input.split_whitespace().skip(parser.index).collect();
            parser.index = parser.words.len();
            Action::LabelScreen(number, (!words.is_empty()).then(|| words.join(" ")))
        }
        Some(Word::Style) if screen_at(parser, 1) => {
            parser.next();
            parser.next();
            Action::ScreenStyle(parser.screen()?, true)
        }
        Some(Word::Delete) if parser.words.get(1) == Some(&Word::Style) && screen_at(parser, 2) => {
            parser.index = 3;
            Action::ScreenStyle(parser.screen()?, false)
        }
        Some(Word::Delete) if target(parser, 1) => {
            parser.next();
            Action::Delete(parser.objects()?)
        }
        Some(Word::Copy | Word::Move) if target(parser, 1) => {
            parser.next();
            let from = parser.objects()?;
            if parser.next() != Some(Word::At) {
                return Err(Error::ExpectedNumber("At".into()));
            }
            let to = parser.objects()?;
            if verb == Some(Word::Copy) { Action::Copy(from, to) } else { Action::Move(from, to) }
        }
        Some(Word::Copy) if parser.words.get(1) == Some(&Word::Style) => {
            parser.next();
            parser.next();
            let from = parser.objects()?;
            if parser.next() != Some(Word::At) {
                return Err(Error::ExpectedNumber("At".into()));
            }
            Action::CopyStyle(from, parser.objects()?)
        }
        Some(Word::Label) if target(parser, 1) => {
            parser.next();
            let objects = parser.objects()?;
            let words: Vec<&str> = input.split_whitespace().skip(parser.index).collect();
            parser.index = parser.words.len();
            Action::Label(objects, (!words.is_empty()).then(|| words.join(" ")))
        }
        Some(Word::Style) if target(parser, 1) => {
            parser.next();
            Action::Style(parser.objects()?)
        }
        Some(Word::Store) if target(parser, 1) => {
            parser.next();
            Action::Store(parser.objects()?)
        }
        Some(Word::Assign) if matches!(parser.words.get(1), Some(Word::Fixture | Word::Group | Word::Selection | Word::Number(_))) && parser.words.contains(&Word::View) => {
            parser.next();
            let fixtures = parser.selection()?;
            if parser.next() != Some(Word::View) {
                return Err(Error::ExpectedNumber("View".into()));
            }
            let Some(Word::Number(text)) = parser.next() else { return Err(Error::ExpectedNumber("View".into())) };
            let (a, b) = split_number(text)?;
            Action::AssignView(fixtures, b.unwrap_or(a) as u16)
        }
        Some(Word::Assign) if target(parser, 1) && !parser.words.iter().any(|w| matches!(w, Word::Exec | Word::At)) => {
            parser.next();
            Action::AssignLayout(parser.objects()?)
        }
        Some(Word::Assign) if target(parser, 1) => {
            parser.next();
            let objects = parser.objects()?;
            let (page, exec) = parser.at_exec()?;
            Action::Assign(objects, page, exec)
        }
        Some(Word::Assign) if parser.words.get(1) == Some(&Word::Icon) => {
            parser.index = 2;
            let Some(Word::Number(text)) = parser.next() else { return Err(Error::ExpectedNumber("Icon".into())) };
            let (a, b) = split_number(text)?;
            let icon = u16::try_from(b.unwrap_or(a)).ok().filter(|n| *n >= 1).ok_or(Error::Unexpected(text.into()))?;
            let target = match parser.peek() {
                Some(Word::Group | Word::Preset | Word::Effect | Word::View | Word::Macro) => IconTarget::Pool(parser.lock_target()?),
                Some(Word::Fixture | Word::Selection | Word::Number(_)) => IconTarget::Fixtures(parser.selection()?),
                Some(other) => return Err(unexpected(other)),
                None => return Err(Error::ExpectedNumber(format!("Icon {icon}: Fixture, Group, Preset…"))),
            };
            Action::AssignIcon(icon, target)
        }
        Some(Word::Assign) if parser.words.get(1) == Some(&Word::MSpeed) => {
            parser.index = 2;
            let number = parser.id("MSpeed")?;
            let number = u8::try_from(number).ok().filter(|n| *n >= 1).ok_or(Error::Unexpected(number.to_string()))?;
            let (page, exec) = parser.at_exec()?;
            Action::AssignMaster(number, page, exec)
        }
        Some(Word::Edit) if parser.words.get(1) == Some(&Word::Effect) => {
            parser.next();
            let Objects::Effects { from, layer, .. } = parser.objects()? else { return Err(Error::Empty) };
            let mut params = Vec::new();
            let tokens: Vec<&str> = input.split_whitespace().collect();
            while parser.index < tokens.len() {
                let token = tokens[parser.index];
                parser.index += 1;
                if token.eq_ignore_ascii_case("form") {
                    let Some(next) = tokens.get(parser.index) else { return Err(Error::ExpectedNumber("Form".into())) };
                    parser.index += 1;
                    params.push(Param::Form(next.parse().map_err(|_| Error::Unexpected((*next).into()))?));
                } else if let Some(rest) = token.strip_prefix('/') {
                    let (name, value) = rest.split_once('=').ok_or(Error::Unexpected(token.into()))?;
                    let bad = || Error::Unexpected(token.into());
                    if name.eq_ignore_ascii_case("form") {
                        params.push(Param::Form(value.parse().map_err(|_| bad())?));
                        continue;
                    }
                    let (a, b) = match value.split_once("..") {
                        Some((a, b)) => (a.parse().map_err(|_| bad())?, b.parse().map_err(|_| bad())?),
                        None => {
                            let v: f32 = value.parse().map_err(|_| bad())?;
                            (v, v)
                        }
                    };
                    params.push(Param::Range(name.to_ascii_lowercase(), a, b));
                } else {
                    return Err(Error::Unexpected(token.into()));
                }
            }
            Action::EditEffect { effect: from, layer: layer.unwrap_or(1), params }
        }
        Some(Word::Edit) if target(parser, 1) => {
            parser.next();
            Action::Edit(parser.objects()?)
        }
        Some(Word::On | Word::Off) => {
            let on = verb == Some(Word::On);
            parser.next();
            if parser.peek() == Some(Word::Exec) {
                parser.next();
                let Some(Word::Number(text)) = parser.next() else { return Err(Error::ExpectedNumber("Exec".into())) };
                let (a, b) = split_number(text)?;
                match b {
                    Some(exec) => Action::Switch(on, None, Some((Some(a as u16), exec))),
                    None => Action::Switch(on, None, Some((None, a))),
                }
            } else {
                Action::Switch(on, Some(parser.objects()?), None)
            }
        }
        Some(Word::Effect) => Action::Run(parser.objects()?),
        Some(Word::Delete) if parser.words.get(1) == Some(&Word::Screen) => {
            parser.next();
            parser.next();
            let (from, to, thru) = parser.numbers()?;
            if from.is_none() && !thru {
                return Err(Error::ExpectedNumber("Screen".into()));
            }
            Action::ClearScreens { from, to, thru }
        }
        Some(Word::Delete) if parser.words.get(1) == Some(&Word::Selection) => {
            parser.next();
            parser.next();
            Action::DeleteSelection
        }
        Some(Word::Lock | Word::Unlock | Word::LockPass) => {
            parser.next();
            let verb = match verb {
                Some(Word::Lock) => LockVerb::Lock,
                Some(Word::Unlock) => LockVerb::Unlock,
                _ => LockVerb::LockPass,
            };
            Action::Lock(verb, parser.lock_target()?)
        }
        Some(Word::Park | Word::Unpark) => {
            parser.next();
            let fixtures = if parser.peek().is_none() { parser.selected.to_vec() } else { parser.selection()? };
            Action::Park(verb == Some(Word::Park), fixtures)
        }
        _ => return Ok(None),
    };
    if let Some(extra) = parser.next() {
        return Err(unexpected(extra));
    }
    Ok(Some(action))
}

#[cfg(test)]
pub fn parse(input: &str, groups: &dyn Fn(u32) -> Vec<u32>) -> Result<Command, Error> {
    parse_with(input, groups, &[])
}

#[cfg(test)]
pub fn parse_with(input: &str, groups: &dyn Fn(u32) -> Vec<u32>, fixtures: &[u32]) -> Result<Command, Error> {
    parse_full(input, groups, fixtures, &[])
}

pub fn parse_full(input: &str, groups: &dyn Fn(u32) -> Vec<u32>, fixtures: &[u32], selected: &[u32]) -> Result<Command, Error> {
    let mut parser = Parser { words: input.split_whitespace().map(word).collect(), index: 0, groups, fixtures, selected };
    if let Some(action) = object_command(&mut parser, input)? {
        return Ok(Command { action: Some(action), ..Default::default() });
    }
    if parser.peek() == Some(Word::Store) {
        parser.next();
        let selection = match parser.peek() {
            Some(Word::Fixture | Word::Number(_)) => Some(parser.selection()?),
            _ => None,
        };
        let store = match parser.next() {
            None => StoreTarget::Pending,
            Some(Word::Group) => StoreTarget::Group(parser.id("Group")?),
            Some(Word::Exec) => {
                let Some(Word::Number(text)) = parser.next() else { return Err(Error::ExpectedNumber("Exec".into())) };
                match text.split_once('.') {
                    Some((page, exec)) => StoreTarget::Exec(
                        Some(page.parse().map_err(|_| Error::Unexpected(text.into()))?),
                        exec.parse().map_err(|_| Error::Unexpected(text.into()))?,
                    ),
                    None => StoreTarget::Exec(None, text.parse().map_err(|_| Error::Unexpected(text.into()))?),
                }
            }
            Some(other) => return Err(unexpected(other)),
        };
        if let Some(extra) = parser.next() {
            return Err(unexpected(extra));
        }
        return Ok(Command { selection, store: Some(store), ..Default::default() });
    }
    if parser.peek() == Some(Word::Edit) {
        parser.next();
        if parser.next() != Some(Word::Exec) {
            return Err(Error::ExpectedNumber("Edit Exec".into()));
        }
        let Some(Word::Number(text)) = parser.next() else { return Err(Error::ExpectedNumber("Exec".into())) };
        let (page, exec) = match text.split_once('.') {
            Some((page, exec)) => (Some(page.parse::<u16>().map_err(|_| Error::Unexpected(text.into()))?), exec),
            None => (None, text),
        };
        let exec: u32 = exec.parse().map_err(|_| Error::Unexpected(text.into()))?;
        let cue = match parser.next() {
            None => None,
            Some(Word::Cue) => Some(parser.id("Cue")?),
            Some(other) => return Err(unexpected(other)),
        };
        if let Some(extra) = parser.next() {
            return Err(unexpected(extra));
        }
        return Ok(Command { edit: Some(EditExec { page, exec, cue }), ..Default::default() });
    }
    if parser.peek() == Some(Word::Page) {
        parser.next();
        let page = parser.id("Page")?;
        if let Some(extra) = parser.next() {
            return Err(unexpected(extra));
        }
        let page = u16::try_from(page).ok().filter(|p| *p >= 1).ok_or(Error::Unexpected(page.to_string()))?;
        return Ok(Command { page: Some(page), ..Default::default() });
    }
    let selection = match parser.peek() {
        None => return Err(Error::Empty),
        Some(Word::Fixture | Word::Group | Word::Number(_) | Word::Selection) => Some(parser.selection()?),
        _ => None,
    };
    if parser.peek() == Some(Word::Effect) {
        let objects = parser.objects()?;
        if let Some(extra) = parser.next() {
            return Err(unexpected(extra));
        }
        return Ok(Command { selection, action: Some(Action::Run(objects)), ..Default::default() });
    }
    if parser.peek() == Some(Word::Attribute) {
        parser.next();
        let Some(Word::Number(text)) = parser.next() else { return Err(Error::ExpectedNumber("Att".into())) };
        let (feature, index) = split_number(text)?;
        let values = match parser.next() {
            Some(Word::At) => match parser.next() {
                Some(Word::Number(text) | Word::Other(text)) => values(text)?,
                Some(Word::Full) => vec![1.0],
                Some(Word::Out) => vec![0.0],
                _ => return Err(Error::ExpectedNumber("At".into())),
            },
            Some(Word::Full) => vec![1.0],
            Some(Word::Out) => vec![0.0],
            _ => return Err(Error::ExpectedNumber("At".into())),
        };
        if let Some(extra) = parser.next() {
            return Err(unexpected(extra));
        }
        let attribute = Action::Attribute { feature: feature as u8, index: index.unwrap_or(1) as u8, values };
        return Ok(Command { selection, action: Some(attribute), ..Default::default() });
    }
    let level = parser.level()?;
    if let Some(extra) = parser.next() {
        return Err(unexpected(extra));
    }
    Ok(Command { selection, level, ..Default::default() })
}

pub fn is_keyword(text: &str) -> bool {
    !matches!(word(text), Word::Number(_) | Word::Other(_))
}

pub fn append(line: &mut String, key: &str) {
    let digit = key.chars().all(|c| c.is_ascii_digit() || c == '.');
    let joins = digit && line.ends_with(|c: char| c.is_ascii_digit() || c == '.');
    if !line.is_empty() && !joins && !line.ends_with(' ') {
        line.push(' ');
    }
    line.push_str(key);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lock_park_screen_and_selection_commands() {
        let action = |input: &str| parse_full(input, &groups, &[1, 2, 3], &[2, 3]).unwrap_or_else(|e| panic!("{input}: {e}")).action;
        assert_eq!(action("Lock Preset 1.1"), Some(Action::Lock(LockVerb::Lock, LockTarget::Pool { kind: PoolWord::Preset, from: Some((1, Some(1))), to: None, thru: false })));
        assert_eq!(action("LockPass Preset Thru"), Some(Action::Lock(LockVerb::LockPass, LockTarget::Pool { kind: PoolWord::Preset, from: None, to: None, thru: true })));
        assert_eq!(action("Unlock Global"), Some(Action::Lock(LockVerb::Unlock, LockTarget::Global)));
        assert_eq!(action("Lock Exec 1.3"), Some(Action::Lock(LockVerb::Lock, LockTarget::Execs(Some((1, Some(3)))))));
        assert_eq!(action("Delete Screen 1.2 Thru"), Some(Action::ClearScreens { from: Some((1, Some(2))), to: None, thru: true }));
        assert_eq!(action("Delete Screen Thru"), Some(Action::ClearScreens { from: None, to: None, thru: true }));
        assert_eq!(action("Copy Screen 1.2 At Screen 1.15"), Some(Action::CopyScreen { from: (1, Some(2)), to: (1, Some(15)), moving: false }));
        assert_eq!(action("Move Screen 3 At 120"), Some(Action::CopyScreen { from: (3, None), to: (120, None), moving: true }));
        assert_eq!(action("Label Screen 1.12 Side stage"), Some(Action::LabelScreen((1, Some(12)), Some("Side stage".into()))));
        assert_eq!(action("Style Screen 1.3"), Some(Action::ScreenStyle((1, Some(3)), true)));
        assert_eq!(action("Delete Style Screen 1.3"), Some(Action::ScreenStyle((1, Some(3)), false)));
        assert_eq!(action("Delete Selection"), Some(Action::DeleteSelection));
        assert_eq!(action("Park Selection"), Some(Action::Park(true, vec![2, 3])));
        assert_eq!(action("Assign Fixture 1 Thru 3 View 2"), Some(Action::AssignView(vec![1, 2, 3], 2)));
        assert_eq!(action("Assign Selection View 1.4"), Some(Action::AssignView(vec![2, 3], 4)));
        assert_eq!(action("Unpark 1 Thru 3"), Some(Action::Park(false, vec![1, 2, 3])));
        let command = parse_full("Selection Preset 4.1", &groups, &[1, 2, 3], &[2, 3]).unwrap();
        assert_eq!((command.selection, command.level), (Some(vec![2, 3]), Some(Level::Preset(4, 1))));
        assert_eq!(crate::show::value_text(0.505), "50.5");
        assert_eq!(crate::show::value_text(1.0), "100");
        assert_eq!(crate::show::value_text(0.3333), "33.33");
        assert_eq!(crate::show::value_text(0.0), "0");
    }

    fn groups(group: u32) -> Vec<u32> {
        match group {
            1 => vec![1, 2, 3],
            2 => vec![11, 12],
            _ => vec![],
        }
    }

    fn parse(input: &str) -> Result<Command, Error> {
        super::parse(input, &groups)
    }

    fn ok(input: &str) -> Command {
        parse(input).unwrap_or_else(|error| panic!("{input}: {error}"))
    }

    #[test]
    fn presets_by_type_and_number() {
        assert_eq!(ok("Fixture 1 Thru 10 At Preset 4.1"), Command { selection: Some((1..=10).collect()), level: Some(Level::Preset(4, 1)), page: None, edit: None, store: None, action: None });
        assert_eq!(ok("Preset 0.12").level, Some(Level::Preset(0, 12)));
        assert_eq!(ok("2 p 2.3").level, Some(Level::Preset(2, 3)));
        assert_eq!(parse("At Preset 4"), Err(Error::BadPreset));
        assert_eq!(parse("At Preset 4.0"), Err(Error::BadPreset));
    }

    #[test]
    fn edit_exec_and_cue() {
        assert_eq!(ok("Edit Exec 1.1 Cue 1").edit, Some(EditExec { page: Some(1), exec: 1, cue: Some(1) }));
        assert_eq!(ok("edit exec 12").edit, Some(EditExec { page: None, exec: 12, cue: None }));
        assert!(parse("Edit 1").is_err());
        assert!(parse("Edit Exec 1.1 Cue").is_err());
    }

    #[test]
    fn store_commands() {
        assert_eq!(ok("Store Fixture 1 Thru 3 Group 4"), Command { selection: Some(vec![1, 2, 3]), level: None, page: None, edit: None, store: Some(StoreTarget::Group(4)), action: None });
        assert_eq!(ok("Store Fixture 2").store, Some(StoreTarget::Pending));
        assert_eq!(ok("Store Group 2").selection, None);
        assert_eq!(ok("Store 5 Exec 1.3").store, Some(StoreTarget::Exec(Some(1), 3)));
        assert!(parse("Store Fixture 1 At 50").is_err());
    }

    #[test]
    fn pages() {
        assert_eq!(ok("Page 2"), Command { selection: None, level: None, page: Some(2), edit: None, store: None, action: None });
        assert_eq!(parse("Page"), Err(Error::ExpectedNumber("Page".into())));
        assert_eq!(parse("Page 0"), Err(Error::Unexpected("0".into())));
        assert_eq!(parse("Page 2 At 5"), Err(Error::Unexpected("At".into())));
    }

    #[test]
    fn groups_select_their_fixtures() {
        assert_eq!(ok("Group 1 + Group 2 At 50"), Command { selection: Some(vec![1, 2, 3, 11, 12]), level: Some(Level::Value(0.5)), page: None, edit: None, store: None, action: None });
        assert_eq!(ok("Group 1 Thru 2 - 2").selection, Some(vec![1, 3, 11, 12]));
        assert_eq!(ok("g 2 + Fixture 5").selection, Some(vec![11, 12, 5]));
        assert_eq!(parse("Group"), Err(Error::ExpectedNumber("Group".into())));
    }

    #[test]
    fn range_with_level() {
        assert_eq!(ok("Fixture 1 Thru 8 At 80"), Command { selection: Some((1..=8).collect()), level: Some(Level::Value(0.8)), page: None, edit: None, store: None, action: None });
    }

    #[test]
    fn shorthand_and_case() {
        assert_eq!(ok("f 3 t 1 @ 50"), Command { selection: Some(vec![3, 2, 1]), level: Some(Level::Value(0.5)), page: None, edit: None, store: None, action: None });
    }

    #[test]
    fn add_and_remove() {
        assert_eq!(ok("Fixture 1 Thru 8 - 4 + 11 Full").selection, Some(vec![1, 2, 3, 5, 6, 7, 8, 11]));
        assert_eq!(ok("1 + Fixture 2 Thru 3").selection, Some(vec![1, 2, 3]));
    }

    #[test]
    fn level_only_applies_to_current_selection() {
        assert_eq!(ok("At 25"), Command { selection: None, level: Some(Level::Value(0.25)), page: None, edit: None, store: None, action: None });
        assert_eq!(ok("Out").level, Some(Level::Value(0.0)));
        assert_eq!(ok("At Full").level, Some(Level::Value(1.0)));
    }

    #[test]
    fn errors() {
        assert_eq!(parse("   "), Err(Error::Empty));
        assert_eq!(parse("Fixture"), Err(Error::ExpectedNumber("Fixture".into())));
        assert_eq!(parse("Fixture 1 At 120"), Err(Error::LevelOutOfRange));
        assert_eq!(parse("Fixture 1 At 50 9"), Err(Error::Unexpected("9".into())));
        assert_eq!(parse("Cue 1"), Err(Error::Unexpected("Cue".into())));
    }

    #[test]
    fn keypad_spacing() {
        let mut line = String::new();
        for key in ["Fixture", "1", "2", "Thru", "2", "0", "At", "5", "0"] {
            append(&mut line, key);
        }
        assert_eq!(line, "Fixture 12 Thru 20 At 50");
    }

    fn full(input: &str) -> Command {
        super::parse_with(input, &groups, &[1, 2, 3, 11, 12]).unwrap_or_else(|error| panic!("{input}: {error}"))
    }

    #[test]
    fn open_thru_selects_everything() {
        assert_eq!(full("Fixture Thru").selection, Some(vec![1, 2, 3, 11, 12]));
        assert_eq!(full("Fixture 3 Thru").selection, Some(vec![3, 11, 12]));
        assert_eq!(full("Fixture Thru 3 At Preset 4.1").level, Some(Level::Preset(4, 1)));
    }

    #[test]
    fn object_commands() {
        let action = |input: &str| ok(input).action.unwrap();
        assert_eq!(action("Delete Preset Thru"), Action::Delete(Objects::Presets { pool: None, from: 0, to: None }));
        assert_eq!(action("Delete Preset 1 Thru"), Action::Delete(Objects::Presets { pool: Some(1), from: 0, to: None }));
        assert_eq!(action("Delete Preset 4.2 Thru 4.6"), Action::Delete(Objects::Presets { pool: Some(4), from: 2, to: Some(6) }));
        assert_eq!(action("Label Preset 4.1 Deep Red"), Action::Label(Objects::Presets { pool: Some(4), from: 1, to: Some(1) }, Some("Deep Red".into())));
        assert_eq!(action("Style Preset 4.1"), Action::Style(Objects::Presets { pool: Some(4), from: 1, to: Some(1) }));
        assert_eq!(
            action("Copy Style Preset 4.1 At Preset 4.2"),
            Action::CopyStyle(Objects::Presets { pool: Some(4), from: 1, to: Some(1) }, Objects::Presets { pool: Some(4), from: 2, to: Some(2) })
        );
        assert_eq!(
            action("Copy Preset 4.1 At Preset 4.5 Thru 4.8"),
            Action::Copy(Objects::Presets { pool: Some(4), from: 1, to: Some(1) }, Objects::Presets { pool: Some(4), from: 5, to: Some(8) })
        );
        assert_eq!(action("Fx 3"), Action::Run(Objects::Effects { from: 3, to: Some(3), layer: None }));
        assert_eq!(ok("Fixture 1 Thru 2 Fx 3").selection, Some(vec![1, 2]));
        assert_eq!(
            action("Edit Fx 1.1 Form 3 /phase=0..360 /speed=30"),
            Action::EditEffect { effect: 1, layer: 1, params: vec![Param::Form(3), Param::Range("phase".into(), 0.0, 360.0), Param::Range("speed".into(), 30.0, 30.0)] }
        );
        assert_eq!(action("Assign Fx 2 Exec 1.4"), Action::Assign(Objects::Effects { from: 2, to: Some(2), layer: None }, Some(1), 4));
        assert_eq!(action("Assign Group 3 At Exec 1.12"), Action::Assign(Objects::Groups { from: 3, to: Some(3) }, Some(1), 12));
        assert_eq!(action("Assign MSpeed 2 At Exec 1.5"), Action::AssignMaster(2, Some(1), 5));
        assert_eq!(action("Assign MSpeed 1 Exec 7"), Action::AssignMaster(1, None, 7));
        assert!(parse("Assign MSpeed 0 At Exec 1.1").is_err());
        assert_eq!(ok("Fixture 1 Att 4.1 At 100/50/0").action, Some(Action::Attribute { feature: 4, index: 1, values: vec![1.0, 0.5, 0.0] }));
        assert_eq!(ok("Att 1.1 At 75").action, Some(Action::Attribute { feature: 1, index: 1, values: vec![0.75] }));
        assert!(parse("Delete Preset 4").is_err());
        assert!(parse("Att 1.1 At 120").is_err());
    }
}
