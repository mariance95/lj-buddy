use std::fmt;

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Level {
    Value(f32),
    Preset(u8, u16),
}

#[derive(Debug, PartialEq)]
pub struct Command {
    pub selection: Option<Vec<u32>>,
    pub level: Option<Level>,
    pub page: Option<u16>,
    pub edit: Option<EditExec>,
    pub store: Option<StoreTarget>,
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
    Thru,
    At,
    Full,
    Out,
    Plus,
    Minus,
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
        "thru" | "t" => Word::Thru,
        "at" | "@" => Word::At,
        "full" => Word::Full,
        "out" => Word::Out,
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

    fn range(&mut self) -> Result<Vec<u32>, Error> {
        let group = self.peek() == Some(Word::Group);
        if matches!(self.peek(), Some(Word::Group | Word::Fixture)) {
            self.next();
        }
        let start = self.id(if group { "Group" } else { "Fixture" })?;
        let numbers: Vec<u32> = if self.peek() == Some(Word::Thru) {
            self.next();
            let end = self.id("Thru")?;
            if start <= end { (start..=end).collect() } else { (end..=start).rev().collect() }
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
        Word::Group => "Group",
        Word::Preset => "Preset",
        Word::Page => "Page",
        Word::Edit => "Edit",
        Word::Exec => "Exec",
        Word::Cue => "Cue",
        Word::Store => "Store",
        Word::Thru => "Thru",
        Word::At => "At",
        Word::Full => "Full",
        Word::Out => "Out",
        Word::Plus => "+",
        Word::Minus => "-",
    };
    Error::Unexpected(text.into())
}

pub fn parse(input: &str, groups: &dyn Fn(u32) -> Vec<u32>) -> Result<Command, Error> {
    let mut parser = Parser { words: input.split_whitespace().map(word).collect(), index: 0, groups };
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
        return Ok(Command { selection, level: None, page: None, edit: None, store: Some(store) });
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
        return Ok(Command { selection: None, level: None, page: None, edit: Some(EditExec { page, exec, cue }), store: None });
    }
    if parser.peek() == Some(Word::Page) {
        parser.next();
        let page = parser.id("Page")?;
        if let Some(extra) = parser.next() {
            return Err(unexpected(extra));
        }
        let page = u16::try_from(page).ok().filter(|p| *p >= 1).ok_or(Error::Unexpected(page.to_string()))?;
        return Ok(Command { selection: None, level: None, page: Some(page), edit: None, store: None });
    }
    let selection = match parser.peek() {
        None => return Err(Error::Empty),
        Some(Word::Fixture | Word::Group | Word::Number(_)) => Some(parser.selection()?),
        _ => None,
    };
    let level = parser.level()?;
    if let Some(extra) = parser.next() {
        return Err(unexpected(extra));
    }
    Ok(Command { selection, level, page: None, edit: None, store: None })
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
        assert_eq!(ok("Fixture 1 Thru 10 At Preset 4.1"), Command { selection: Some((1..=10).collect()), level: Some(Level::Preset(4, 1)), page: None, edit: None, store: None });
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
        assert_eq!(ok("Store Fixture 1 Thru 3 Group 4"), Command { selection: Some(vec![1, 2, 3]), level: None, page: None, edit: None, store: Some(StoreTarget::Group(4)) });
        assert_eq!(ok("Store Fixture 2").store, Some(StoreTarget::Pending));
        assert_eq!(ok("Store Group 2").selection, None);
        assert_eq!(ok("Store 5 Exec 1.3").store, Some(StoreTarget::Exec(Some(1), 3)));
        assert!(parse("Store Fixture 1 At 50").is_err());
    }

    #[test]
    fn pages() {
        assert_eq!(ok("Page 2"), Command { selection: None, level: None, page: Some(2), edit: None, store: None });
        assert_eq!(parse("Page"), Err(Error::ExpectedNumber("Page".into())));
        assert_eq!(parse("Page 0"), Err(Error::Unexpected("0".into())));
        assert_eq!(parse("Page 2 At 5"), Err(Error::Unexpected("At".into())));
    }

    #[test]
    fn groups_select_their_fixtures() {
        assert_eq!(ok("Group 1 + Group 2 At 50"), Command { selection: Some(vec![1, 2, 3, 11, 12]), level: Some(Level::Value(0.5)), page: None, edit: None, store: None });
        assert_eq!(ok("Group 1 Thru 2 - 2").selection, Some(vec![1, 3, 11, 12]));
        assert_eq!(ok("g 2 + Fixture 5").selection, Some(vec![11, 12, 5]));
        assert_eq!(parse("Group"), Err(Error::ExpectedNumber("Group".into())));
    }

    #[test]
    fn range_with_level() {
        assert_eq!(ok("Fixture 1 Thru 8 At 80"), Command { selection: Some((1..=8).collect()), level: Some(Level::Value(0.8)), page: None, edit: None, store: None });
    }

    #[test]
    fn shorthand_and_case() {
        assert_eq!(ok("f 3 t 1 @ 50"), Command { selection: Some(vec![3, 2, 1]), level: Some(Level::Value(0.5)), page: None, edit: None, store: None });
    }

    #[test]
    fn add_and_remove() {
        assert_eq!(ok("Fixture 1 Thru 8 - 4 + 11 Full").selection, Some(vec![1, 2, 3, 5, 6, 7, 8, 11]));
        assert_eq!(ok("1 + Fixture 2 Thru 3").selection, Some(vec![1, 2, 3]));
    }

    #[test]
    fn level_only_applies_to_current_selection() {
        assert_eq!(ok("At 25"), Command { selection: None, level: Some(Level::Value(0.25)), page: None, edit: None, store: None });
        assert_eq!(ok("Out").level, Some(Level::Value(0.0)));
        assert_eq!(ok("At Full").level, Some(Level::Value(1.0)));
    }

    #[test]
    fn errors() {
        assert_eq!(parse("   "), Err(Error::Empty));
        assert_eq!(parse("Fixture"), Err(Error::ExpectedNumber("Fixture".into())));
        assert_eq!(parse("Fixture 1 Thru"), Err(Error::ExpectedNumber("Thru".into())));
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
}
