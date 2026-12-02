use serde::{Deserialize, Serialize};

use crate::effects::Channel;
use crate::show::Kind;

const FORMAT: &str = "lj-buddy-fixture";

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FixtureType {
    pub manufacturer: String,
    pub name: String,
    pub short_name: String,
    pub kind: String,
    pub modes: Vec<Mode>,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Mode {
    pub name: String,
    pub channels: Vec<TypeChannel>,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TypeChannel {
    pub name: String,
    pub attribute: String,
    pub index: u32,
    pub cell: u16,
    pub offsets: Vec<u16>,
    pub default: u16,
    pub ranges: Vec<Slot>,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Slot {
    pub from: u16,
    pub to: u16,
    pub name: String,
    pub kind: String,
    pub color: String,
}

#[derive(Deserialize)]
struct File {
    #[serde(default)]
    format: String,
    #[serde(default)]
    version: u32,
    #[serde(flatten)]
    fixture: FixtureType,
}

pub fn channel_of(attribute: &str) -> Option<Channel> {
    Some(match attribute {
        "dimmer" => Channel::Dimmer,
        "shutter" => Channel::Shutter,
        "pan" => Channel::Pan,
        "tilt" => Channel::Tilt,
        "pan-tilt-speed" => Channel::Speed,
        "red" => Channel::Red,
        "green" => Channel::Green,
        "blue" => Channel::Blue,
        "white" => Channel::White,
        "color-wheel" => Channel::ColourWheel,
        "gobo-wheel" => Channel::Gobo,
        "gobo-rotation" => Channel::GoboRotation,
        "prism" => Channel::Prism,
        "prism-rotation" => Channel::PrismRotation,
        "focus" => Channel::Focus,
        "zoom" => Channel::Zoom,
        "iris" => Channel::Iris,
        "frost" => Channel::Frost,
        "lamp" | "reset" | "control" => Channel::Control,
        _ => return None,
    })
}

impl FixtureType {
    pub fn read(bytes: &[u8]) -> Result<Self, String> {
        let file: File = serde_json::from_slice(bytes).map_err(|e| format!("Not a fixture file: {e}"))?;
        if file.format != FORMAT {
            return Err("This JSON is not an LJ Buddy fixture. Convert it with the Fixture Converter first.".into());
        }
        if file.version > 1 {
            return Err(format!("Fixture format version {} is newer than this console", file.version));
        }
        if file.fixture.modes.iter().all(|m| m.channels.is_empty()) {
            return Err("The fixture has no channels".into());
        }
        Ok(file.fixture)
    }

    pub fn key(&self) -> String {
        format!("{} {}", self.manufacturer.trim(), self.name.trim()).trim().to_string()
    }

    pub fn short(&self) -> &str {
        if self.short_name.is_empty() { &self.name } else { &self.short_name }
    }

    pub fn base_kind(&self) -> Kind {
        match self.kind.as_str() {
            "moving-head" | "scanner" => Kind::Spot,
            "dimmer" | "strobe" => Kind::Blinder,
            _ => Kind::Wash,
        }
    }
}

impl Mode {
    pub fn footprint(&self) -> u16 {
        self.channels.iter().flat_map(|c| c.offsets.iter().copied()).max().unwrap_or(1)
    }

    pub fn cells(&self) -> u16 {
        self.channels.iter().map(|c| c.cell).max().unwrap_or(0)
    }

    pub fn channels_for(&self, cell: u16) -> Vec<Channel> {
        let mut list: Vec<Channel> = self.channels.iter().filter(|c| c.cell == cell).filter_map(|c| channel_of(&c.attribute)).collect();
        if list.contains(&Channel::Red) {
            list.extend([Channel::Green, Channel::Blue]);
        }
        list.sort();
        list.dedup();
        list
    }
}

pub fn library_folder() -> Option<std::path::PathBuf> {
    crate::file::shows_folder().parent().map(|p| p.join("Fixtures"))
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub const BAR: &str = r#"{
        "format": "lj-buddy-fixture", "version": 1,
        "manufacturer": "Test", "name": "Bar 3", "kind": "led",
        "modes": [{ "name": "Cells", "channels": [
            { "name": "Dimmer", "attribute": "dimmer", "offsets": [1] },
            { "name": "Red 1", "attribute": "red", "cell": 1, "offsets": [2] },
            { "name": "Green 1", "attribute": "green", "cell": 1, "offsets": [3] },
            { "name": "Blue 1", "attribute": "blue", "cell": 1, "offsets": [4] },
            { "name": "Red 2", "attribute": "red", "cell": 2, "offsets": [5] },
            { "name": "Green 2", "attribute": "green", "cell": 2, "offsets": [6] },
            { "name": "Blue 2", "attribute": "blue", "cell": 2, "offsets": [7] },
            { "name": "Pan", "attribute": "pan", "offsets": [8, 9] }
        ]}]
    }"#;

    #[test]
    fn reads_converter_files() {
        let fixture = FixtureType::read(BAR.as_bytes()).unwrap();
        assert_eq!(fixture.key(), "Test Bar 3");
        let mode = &fixture.modes[0];
        assert_eq!(mode.footprint(), 9);
        assert_eq!(mode.cells(), 2);
        assert_eq!(mode.channels_for(0), vec![Channel::Dimmer, Channel::Pan]);
        assert_eq!(mode.channels_for(2), vec![Channel::Red, Channel::Green, Channel::Blue]);
        assert!(FixtureType::read(b"{\"name\": \"x\"}").is_err());
    }
}
