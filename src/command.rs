use std::fmt;

#[derive(Debug, PartialEq)]
pub struct Command {
    pub selection: Option<Vec<u32>>,
    pub level: Option<f32>,
}

#[derive(Debug, PartialEq)]
pub enum Error {
    Empty,
    ExpectedNumber(String),
    Unexpected(String),
    LevelOutOfRange,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Empty => write!(f, "Nothing to do"),
            Error::ExpectedNumber(after) => write!(f, "Expected a number after {after}"),
            Error::Unexpected(word) => write!(f, "Unexpected \"{word}\""),
            Error::LevelOutOfRange => write!(f, "Level must be between 0 and 100"),
        }
    }
}

#[derive(Debug, PartialEq, Clone, Copy)]
enum Word<'a> {
    Fixture,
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

struct Parser<'a> {
    words: Vec<Word<'a>>,
    index: usize,
}

impl<'a> Parser<'a> {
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
        if self.peek() == Some(Word::Fixture) {
            self.next();
        }
        let start = self.id("Fixture")?;
        if self.peek() != Some(Word::Thru) {
            return Ok(vec![start]);
        }
        self.next();
        let end = self.id("Thru")?;
        Ok(if start <= end { (start..=end).collect() } else { (end..=start).rev().collect() })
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

    fn level(&mut self) -> Result<Option<f32>, Error> {
        match self.next() {
            None => Ok(None),
            Some(Word::Full) => Ok(Some(1.0)),
            Some(Word::Out) => Ok(Some(0.0)),
            Some(Word::At) => match self.next() {
                Some(Word::Full) => Ok(Some(1.0)),
                Some(Word::Out) => Ok(Some(0.0)),
                Some(Word::Number(text)) => {
                    let value: f32 = text.parse().map_err(|_| Error::Unexpected(text.into()))?;
                    if (0.0..=100.0).contains(&value) { Ok(Some(value / 100.0)) } else { Err(Error::LevelOutOfRange) }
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
        Word::Thru => "Thru",
        Word::At => "At",
        Word::Full => "Full",
        Word::Out => "Out",
        Word::Plus => "+",
        Word::Minus => "-",
    };
    Error::Unexpected(text.into())
}

pub fn parse(input: &str) -> Result<Command, Error> {
    let mut parser = Parser { words: input.split_whitespace().map(word).collect(), index: 0 };
    let selection = match parser.peek() {
        None => return Err(Error::Empty),
        Some(Word::Fixture) | Some(Word::Number(_)) => Some(parser.selection()?),
        _ => None,
    };
    let level = parser.level()?;
    if let Some(extra) = parser.next() {
        return Err(unexpected(extra));
    }
    Ok(Command { selection, level })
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

    fn ok(input: &str) -> Command {
        parse(input).unwrap_or_else(|error| panic!("{input}: {error}"))
    }

    #[test]
    fn range_with_level() {
        assert_eq!(ok("Fixture 1 Thru 8 At 80"), Command { selection: Some((1..=8).collect()), level: Some(0.8) });
    }

    #[test]
    fn shorthand_and_case() {
        assert_eq!(ok("f 3 t 1 @ 50"), Command { selection: Some(vec![3, 2, 1]), level: Some(0.5) });
    }

    #[test]
    fn add_and_remove() {
        assert_eq!(ok("Fixture 1 Thru 8 - 4 + 11 Full").selection, Some(vec![1, 2, 3, 5, 6, 7, 8, 11]));
        assert_eq!(ok("1 + Fixture 2 Thru 3").selection, Some(vec![1, 2, 3]));
    }

    #[test]
    fn level_only_applies_to_current_selection() {
        assert_eq!(ok("At 25"), Command { selection: None, level: Some(0.25) });
        assert_eq!(ok("Out").level, Some(0.0));
        assert_eq!(ok("At Full").level, Some(1.0));
    }

    #[test]
    fn errors() {
        assert_eq!(parse("   "), Err(Error::Empty));
        assert_eq!(parse("Fixture"), Err(Error::ExpectedNumber("Fixture".into())));
        assert_eq!(parse("Fixture 1 Thru"), Err(Error::ExpectedNumber("Thru".into())));
        assert_eq!(parse("Fixture 1 At 120"), Err(Error::LevelOutOfRange));
        assert_eq!(parse("Fixture 1 At 50 9"), Err(Error::Unexpected("9".into())));
        assert_eq!(parse("Group 1"), Err(Error::Unexpected("Group".into())));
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
