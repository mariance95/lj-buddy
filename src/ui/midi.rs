//! MIDI in: every MIDI input of the computer is listened to, and Remote Inputs Setup decides what each note
//! or controller plays.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

use super::Console;
use crate::extras::{RemoteSource, RemoteType};

/// A note or a controller, as it came in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum MidiKind {
    Note,
    Control,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) struct MidiMessage {
    pub kind: MidiKind,
    /// 1 to 16.
    pub channel: u8,
    /// The note or the controller number.
    pub number: u8,
    /// Velocity or controller value, 0 to 127 (0 for a note off).
    pub value: u8,
}

impl MidiMessage {
    /// Note on, note off and control change; anything else is left out.
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        let (&status, rest) = bytes.split_first()?;
        let channel = (status & 0x0f) + 1;
        let (&number, rest) = rest.split_first()?;
        let value = rest.first().copied().unwrap_or(0);
        match status & 0xf0 {
            0x90 => Some(Self { kind: MidiKind::Note, channel, number, value }),
            0x80 => Some(Self { kind: MidiKind::Note, channel, number, value: 0 }),
            0xb0 => Some(Self { kind: MidiKind::Control, channel, number, value }),
            _ => None,
        }
    }

    /// Pressed: a note held down, a controller over half.
    pub fn pressed(&self) -> bool {
        match self.kind {
            MidiKind::Note => self.value > 0,
            MidiKind::Control => self.value >= 64,
        }
    }

    pub fn level(&self) -> f32 {
        self.value as f32 / 127.0
    }

    pub fn text(&self) -> String {
        match self.kind {
            MidiKind::Note if self.value == 0 => format!("Note {} off · ch {}", self.number, self.channel),
            MidiKind::Note => format!("Note {} on · velocity {} · ch {}", self.number, self.value, self.channel),
            MidiKind::Control => format!("Controller {} · value {} · ch {}", self.number, self.value, self.channel),
        }
    }
}

/// The MIDI inputs open now and the messages waiting.
#[derive(Default)]
pub(super) struct MidiIn {
    #[cfg(not(target_arch = "wasm32"))]
    connections: Vec<(String, midir::MidiInputConnection<()>)>,
    queue: Arc<Mutex<Vec<MidiMessage>>>,
    scanned: Option<f64>,
    /// The inputs being listened to.
    pub ports: Vec<String>,
    /// Inputs that could not be opened (another program has them…).
    pub failed: Vec<String>,
    /// The last message, for the monitor in Remote Inputs Setup.
    pub last: Option<MidiMessage>,
}

impl MidiIn {
    /// Messages for the console to play, oldest first.
    pub fn take(&mut self) -> Vec<MidiMessage> {
        let messages = self.queue.lock().map(|mut q| std::mem::take(&mut *q)).unwrap_or_default();
        if let Some(last) = messages.last() {
            self.last = Some(last.clone());
        }
        messages
    }

    /// A message as if it came from a device (tests, and the web console later).
    #[cfg(test)]
    pub fn inject(&self, message: MidiMessage) {
        if let Ok(mut queue) = self.queue.lock() {
            queue.push(message);
        }
    }

    /// Opens inputs plugged in since the last look and lets go of the ones taken out; every 2 seconds.
    pub fn scan(&mut self, ctx: &egui::Context, now: f64) {
        if cfg!(test) || self.scanned.is_some_and(|at| now - at < 2.0) {
            return;
        }
        self.scanned = Some(now);
        #[cfg(not(target_arch = "wasm32"))]
        self.reconnect(ctx);
        #[cfg(target_arch = "wasm32")]
        let _ = ctx;
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn reconnect(&mut self, ctx: &egui::Context) {
        let Ok(probe) = midir::MidiInput::new("LJ Buddy") else { return };
        let names: Vec<String> = probe.ports().iter().filter_map(|p| probe.port_name(p).ok()).collect();
        // Unplugged inputs are closed.
        self.connections.retain(|(name, _)| names.contains(name));
        self.failed.retain(|name| names.contains(name));
        for (index, name) in names.iter().enumerate() {
            if self.connections.iter().any(|(open, _)| open == name) || self.failed.contains(name) {
                continue;
            }
            let Ok(mut input) = midir::MidiInput::new("LJ Buddy") else { continue };
            input.ignore(midir::Ignore::All);
            let Some(port) = input.ports().get(index).cloned() else { continue };
            let (queue, ctx) = (self.queue.clone(), ctx.clone());
            let opened = input.connect(
                &port,
                "lj-buddy-in",
                move |_, bytes, _| {
                    if let Some(message) = MidiMessage::parse(bytes)
                        && let Ok(mut queue) = queue.lock()
                    {
                        queue.push(message);
                        ctx.request_repaint();
                    }
                },
                (),
            );
            match opened {
                Ok(connection) => self.connections.push((name.clone(), connection)),
                Err(_) => self.failed.push(name.clone()),
            }
        }
        self.ports = self.connections.iter().map(|(name, _)| name.clone()).collect();
    }
}

impl Console {
    /// Plays what came in by MIDI, as Remote Inputs Setup says.
    pub(super) fn midi_tick(&mut self, ctx: &egui::Context) {
        let now = self.now;
        self.midi.scan(ctx, now);
        let messages = self.midi.take();
        if messages.is_empty() {
            return;
        }
        for message in messages {
            if let Some(row) = self.midi_learn.take() {
                if let Some(input) = self.show.remote_inputs.get_mut(row) {
                    input.input = message.number as u16;
                    input.channel = message.channel;
                    self.message = Ok(format!("{} learned: {}", input.name, message.text()));
                }
                continue;
            }
            if self.show.remotes_off.contains(&RemoteSource::Midi) {
                continue;
            }
            self.midi_play(&message, now);
        }
    }

    fn midi_play(&mut self, message: &MidiMessage, now: f64) {
        let matching: Vec<usize> = self
            .show
            .remote_inputs
            .iter()
            .enumerate()
            .filter(|(_, r)| r.source == RemoteSource::Midi && r.input == message.number as u16 && (r.channel == 0 || r.channel == message.channel))
            .map(|(i, _)| i)
            .collect();
        for row in matching {
            let input = self.show.remote_inputs[row].clone();
            let pressed = message.pressed();
            // Buttons act on the edge: once when pressed, once when let go.
            let was = self.midi_held.contains(&row);
            let edge = pressed != was;
            if pressed {
                self.midi_held.insert(row);
            } else {
                self.midi_held.remove(&row);
            }
            match input.kind {
                RemoteType::None => {}
                RemoteType::Exec => {
                    let page = if input.page == 0 { self.page } else { input.page };
                    let index = input.executor;
                    if input.button == 0 {
                        self.exec_fader(page, index, message.level(), now);
                        continue;
                    }
                    if !edge {
                        continue;
                    }
                    let action = self.executor(page, index).actions.get(input.button as usize - 1).copied().unwrap_or(crate::playback::Action::None);
                    match (pressed, action.held()) {
                        (true, true) => self.exec_press(page, index, action, now),
                        (true, false) => self.exec_action(page, index, action, now),
                        (false, true) => self.exec_release(page, index),
                        (false, false) => {}
                    }
                }
                RemoteType::Cmd if edge && pressed && !input.command.trim().is_empty() => self.run_line(&input.command),
                RemoteType::Hardkey if edge && pressed && !input.keycode.is_empty() => self.console_key(&input.keycode),
                _ => {}
            }
        }
    }

    /// Lines held down by MIDI, so a held line is let go when its note stops.
    pub(super) fn midi_reset(&mut self) {
        self.midi_held = BTreeSet::new();
    }
}

#[cfg(test)]
mod tests {
    use super::{MidiKind, MidiMessage};

    #[test]
    fn notes_and_controllers_are_read() {
        assert_eq!(MidiMessage::parse(&[0x91, 60, 100]), Some(MidiMessage { kind: MidiKind::Note, channel: 2, number: 60, value: 100 }));
        let off = MidiMessage::parse(&[0x80, 60, 64]).unwrap();
        assert!(!off.pressed() && off.value == 0);
        assert!(!MidiMessage::parse(&[0x90, 60, 0]).unwrap().pressed(), "a note on at velocity 0 is a note off");
        let control = MidiMessage::parse(&[0xb0, 7, 127]).unwrap();
        assert_eq!((control.kind, control.level()), (MidiKind::Control, 1.0));
        assert_eq!(MidiMessage::parse(&[0xf8]), None, "clock and other messages are left out");
    }
}
