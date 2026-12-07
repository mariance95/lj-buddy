//! What is playing right now: it is saved every few seconds apart from the show, so a console that closes or
//! crashes in the middle of a show opens again where it was, and the DMX output starts by itself.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::Console;
use crate::effects::{Channel, Run};
use crate::playback::{ExecState, Hold, Values};
use crate::show::{Attribute, Touched};

pub(super) const LIVE_KEY: &str = "live";

#[derive(Serialize, Deserialize)]
struct ExecSnapshot {
    active: bool,
    cue: usize,
    elapsed: f64,
    from: BTreeMap<u32, Values>,
    hold: Option<Hold>,
    rate: f32,
}

#[derive(Serialize, Deserialize)]
struct EffectSnapshot {
    id: u32,
    run: Option<Run>,
    master: f32,
    rate: f32,
}

#[derive(Serialize, Deserialize)]
pub(super) struct LiveState {
    programmer: BTreeMap<u32, Touched>,
    applied: BTreeMap<u32, BTreeMap<Channel, (Attribute, u16)>>,
    universal: Values,
    selection: Vec<u32>,
    effects: Vec<EffectSnapshot>,
    playback: Vec<((u16, u32), ExecSnapshot)>,
    exec_effects: BTreeSet<u32>,
    master: f32,
    blackout: bool,
}

impl Console {
    pub(super) fn live_state(&self) -> LiveState {
        let now = self.now;
        let effects = self
            .show
            .effects
            .iter()
            .map(|e| EffectSnapshot {
                id: e.id,
                run: e.run.clone().map(|mut run| {
                    run.started -= now;
                    run.released = run.released.map(|t| t - now);
                    run
                }),
                master: e.master,
                rate: e.rate,
            })
            .collect();
        let playback = self
            .playback
            .iter()
            .filter(|(_, state)| state.shown() || state.cue > 0)
            .map(|(key, state)| {
                let snapshot = ExecSnapshot { active: state.active, cue: state.cue, elapsed: now - state.started, from: state.from.clone(), hold: state.hold, rate: state.rate };
                (*key, snapshot)
            })
            .collect();
        LiveState {
            programmer: self.show.programmer.clone(),
            applied: self.show.applied.clone(),
            universal: self.show.universal.clone(),
            selection: self.show.selection.clone(),
            effects,
            playback,
            exec_effects: self.exec_effects.clone(),
            master: self.master,
            blackout: self.blackout,
        }
    }

    pub(super) fn restore_live(&mut self, live: LiveState) {
        let now = self.now;
        let fixtures: Vec<u32> = self.show.fixtures.iter().map(|f| f.id).collect();
        self.show.programmer = live.programmer.into_iter().filter(|(id, _)| fixtures.contains(id)).collect();
        self.show.applied = live.applied.into_iter().filter(|(id, _)| fixtures.contains(id)).collect();
        self.show.universal = live.universal;
        self.show.selection = live.selection.into_iter().filter(|id| fixtures.contains(id)).collect();
        for snapshot in live.effects {
            if let Some(effect) = self.show.effects.iter_mut().find(|e| e.id == snapshot.id) {
                effect.run = snapshot.run.map(|mut run| {
                    run.started += now;
                    run.released = run.released.map(|t| t + now);
                    run
                });
                effect.master = snapshot.master;
                effect.rate = snapshot.rate;
            }
        }
        self.playback = live
            .playback
            .into_iter()
            .map(|(key, s)| (key, ExecState { active: s.active, cue: s.cue, started: now - s.elapsed, from: s.from, hold: s.hold, rate: s.rate, taps: Vec::new() }))
            .collect();
        self.exec_effects = live.exec_effects;
        self.master = live.master;
        self.blackout = live.blackout;
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn start_output(&mut self) {
        if self.transmitter.is_none() {
            self.transmitter = Some(crate::transmit::Transmitter::start());
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn transmit_tick(&mut self, now: f64) {
        if self.transmitter.is_none() || self.settings.output.routes.is_empty() {
            if let Some(transmitter) = &self.transmitter {
                transmitter.send(&[], BTreeMap::new());
            }
            return;
        }
        let looks = self.live(now);
        let universes = self.show.dmx(&looks);
        if let Some(transmitter) = &self.transmitter {
            transmitter.send(&self.settings.output.routes, universes);
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub(super) fn transmit_tick(&mut self, _now: f64) {}

    pub(super) fn universes_out(&self) -> usize {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(transmitter) = &self.transmitter {
            return transmitter.states().iter().filter(|(_, s)| *s == crate::transmit::LinkState::Sending).count();
        }
        self.settings.output.routes.len()
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Console {
    pub const BOOT_STEPS: usize = 4;

    /// One step of the start, run while the splash shows; true when the step is done.
    pub fn boot(&mut self, step: usize, waited: f64) -> (String, bool) {
        match step {
            0 => {
                self.adapters = crate::output::adapters();
                ("Looking for network adapters".into(), true)
            }
            1 => {
                self.usb_devices = crate::output::usb_devices();
                ("Looking for USB-DMX interfaces".into(), true)
            }
            2 => {
                self.start_output();
                self.transmit_tick(self.now);
                ("Connecting the DMX outputs".into(), true)
            }
            _ => {
                let routes = self.settings.output.routes.len();
                let states = self.transmitter.as_ref().map_or(0, |t| t.states().len());
                let done = states >= routes || waited > 3.0;
                let text = if routes == 0 { "No DMX outputs set up yet".to_string() } else { format!("{} of {routes} universes out", self.universes_out()) };
                (text, done)
            }
        }
    }

    pub fn resumed(&self) -> bool {
        self.playback.values().any(|s| s.shown()) || self.show.running() || !self.show.programmer.is_empty()
    }
}
