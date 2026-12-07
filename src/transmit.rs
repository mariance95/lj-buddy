//! Sends the DMX of every route in the Output setup: Art-Net and sACN over the network, and USB-DMX
//! interfaces (Enttec DMX USB Pro and its clones, or Open DMX). A thread keeps sending the latest frame
//! about 40 times a second and opens again whatever connection drops, so after a restart or an unplugged
//! cable the show goes on by itself.

use std::collections::BTreeMap;
use std::io::Write;
use std::net::{Ipv4Addr, SocketAddrV4, UdpSocket};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::output::{Protocol, Route, UsbDevice, sacn_multicast};
use crate::show::UNIVERSE_SIZE;

const ARTNET_PORT: u16 = 6454;
const SACN_PORT: u16 = 5568;
const PERIOD: Duration = Duration::from_millis(25);
const RETRY: Duration = Duration::from_secs(2);

pub type Universes = BTreeMap<u16, Vec<u8>>;

#[derive(Clone, PartialEq, Debug)]
pub enum LinkState {
    Sending,
    Waiting(String),
}

#[derive(Default)]
struct Shared {
    routes: Vec<Route>,
    universes: Universes,
    states: Vec<(u16, LinkState)>,
    stop: bool,
}

pub struct Transmitter {
    shared: Arc<Mutex<Shared>>,
}

impl Transmitter {
    pub fn start() -> Self {
        let shared = Arc::new(Mutex::new(Shared::default()));
        let worker = shared.clone();
        std::thread::Builder::new().name("dmx-out".into()).spawn(move || run(worker)).ok();
        Self { shared }
    }

    pub fn send(&self, routes: &[Route], universes: Universes) {
        if let Ok(mut shared) = self.shared.lock() {
            if shared.routes != routes {
                shared.routes = routes.to_vec();
            }
            shared.universes = universes;
        }
    }

    pub fn states(&self) -> Vec<(u16, LinkState)> {
        self.shared.lock().map(|s| s.states.clone()).unwrap_or_default()
    }
}

impl Drop for Transmitter {
    fn drop(&mut self) {
        if let Ok(mut shared) = self.shared.lock() {
            shared.stop = true;
        }
    }
}

pub fn artnet_packet(universe: u16, sequence: u8, data: &[u8]) -> Vec<u8> {
    let port = universe.saturating_sub(1);
    let mut packet = Vec::with_capacity(18 + data.len());
    packet.extend_from_slice(b"Art-Net\0");
    packet.extend_from_slice(&0x5000u16.to_le_bytes());
    packet.extend_from_slice(&[0, 14, sequence, 0, (port & 0xff) as u8, ((port >> 8) & 0x7f) as u8]);
    packet.extend_from_slice(&(data.len() as u16).to_be_bytes());
    packet.extend_from_slice(data);
    packet
}

pub fn sacn_packet(universe: u16, sequence: u8, cid: [u8; 16], data: &[u8]) -> Vec<u8> {
    let slots = data.len() + 1;
    let mut p = Vec::with_capacity(126 + slots);
    let flags = |length: usize| (0x7000 | length as u16).to_be_bytes();
    p.extend_from_slice(&[0x00, 0x10, 0x00, 0x00]);
    p.extend_from_slice(b"ASC-E1.17\0\0\0");
    p.extend_from_slice(&flags(109 + slots));
    p.extend_from_slice(&0x0000_0004u32.to_be_bytes());
    p.extend_from_slice(&cid);
    p.extend_from_slice(&flags(87 + slots));
    p.extend_from_slice(&0x0000_0002u32.to_be_bytes());
    let mut name = [0u8; 64];
    name[..8].copy_from_slice(b"LJ Buddy");
    p.extend_from_slice(&name);
    p.extend_from_slice(&[100, 0, 0, sequence, 0]);
    p.extend_from_slice(&universe.to_be_bytes());
    p.extend_from_slice(&flags(10 + slots));
    p.extend_from_slice(&[0x02, 0xa1, 0x00, 0x00, 0x00, 0x01]);
    p.extend_from_slice(&(slots as u16).to_be_bytes());
    p.push(0);
    p.extend_from_slice(data);
    p
}

pub fn pro_message(label: u8, data: &[u8]) -> Vec<u8> {
    let mut message = Vec::with_capacity(data.len() + 5);
    message.extend_from_slice(&[0x7e, label, (data.len() & 0xff) as u8, (data.len() >> 8) as u8]);
    message.extend_from_slice(data);
    message.push(0xe7);
    message
}

fn cid() -> [u8; 16] {
    let host = std::env::var("COMPUTERNAME").or_else(|_| std::env::var("HOSTNAME")).unwrap_or_default();
    let mut cid = *b"LJBuddy-sACN-CID";
    for (i, byte) in host.bytes().enumerate() {
        cid[i % 16] ^= byte;
    }
    cid
}

enum Usb {
    Pro(Box<dyn serialport::SerialPort>),
    Open(Box<dyn serialport::SerialPort>),
}

impl Usb {
    fn open(device: &UsbDevice) -> Result<Usb, String> {
        let port = find_port(device).ok_or_else(|| format!("{} is not connected", device.name))?;
        let mut serial = serialport::new(&port, 250_000)
            .data_bits(serialport::DataBits::Eight)
            .stop_bits(serialport::StopBits::Two)
            .parity(serialport::Parity::None)
            .timeout(Duration::from_millis(400))
            .open()
            .map_err(|e| format!("{port}: {e}"))?;
        let _ = serial.write_request_to_send(false);
        if probe_pro(serial.as_mut()) { Ok(Usb::Pro(serial)) } else { Ok(Usb::Open(serial)) }
    }

    fn send(&mut self, data: &[u8]) -> std::io::Result<()> {
        let mut frame = Vec::with_capacity(data.len() + 1);
        frame.push(0);
        frame.extend_from_slice(data);
        match self {
            Usb::Pro(port) => port.write_all(&pro_message(6, &frame)),
            Usb::Open(port) => {
                port.set_break().map_err(std::io::Error::other)?;
                std::thread::sleep(Duration::from_millis(1));
                port.clear_break().map_err(std::io::Error::other)?;
                port.write_all(&frame)
            }
        }
    }
}

fn find_port(device: &UsbDevice) -> Option<String> {
    let current = crate::output::usb_devices();
    current.iter().find(|d| d.same_device(device)).map(|d| d.port.clone())
}

fn probe_pro(port: &mut dyn serialport::SerialPort) -> bool {
    let _ = port.clear(serialport::ClearBuffer::All);
    if port.write_all(&pro_message(10, &[])).is_err() {
        return false;
    }
    let mut reply = [0u8; 16];
    let started = Instant::now();
    let mut got = Vec::new();
    while started.elapsed() < Duration::from_millis(400) {
        match port.read(&mut reply) {
            Ok(n) if n > 0 => {
                got.extend_from_slice(&reply[..n]);
                if got.first() == Some(&0x7e) && got.contains(&0xe7) {
                    return true;
                }
            }
            _ => break,
        }
    }
    false
}

#[derive(Default)]
struct Links {
    sockets: BTreeMap<Ipv4Addr, UdpSocket>,
    usb: BTreeMap<String, Usb>,
    failed: BTreeMap<String, (Instant, String)>,
    sequence: u8,
}

impl Links {
    fn socket(&mut self, local: Ipv4Addr) -> std::io::Result<&UdpSocket> {
        if !self.sockets.contains_key(&local) {
            let socket = UdpSocket::bind(SocketAddrV4::new(local, 0))?;
            socket.set_broadcast(true)?;
            let _ = socket.set_multicast_ttl_v4(4);
            self.sockets.insert(local, socket);
        }
        Ok(&self.sockets[&local])
    }

    fn send(&mut self, route: &Route, data: &[u8], cid: [u8; 16]) -> LinkState {
        let key = route_key(route);
        if let Some((when, error)) = self.failed.get(&key) {
            if when.elapsed() < RETRY {
                return LinkState::Waiting(error.clone());
            }
        }
        let result = match route.protocol {
            Protocol::UsbDmx => self.send_usb(route, data),
            protocol => self.send_network(route, protocol, data, cid),
        };
        match result {
            Ok(()) => {
                self.failed.remove(&key);
                LinkState::Sending
            }
            Err(error) => {
                self.sockets.retain(|ip, _| Some(*ip) != route.adapter.as_ref().map(|a| a.ip));
                self.usb.remove(&key);
                self.failed.insert(key, (Instant::now(), error.clone()));
                LinkState::Waiting(error)
            }
        }
    }

    fn send_network(&mut self, route: &Route, protocol: Protocol, data: &[u8], cid: [u8; 16]) -> Result<(), String> {
        let local = route.adapter.as_ref().map_or(Ipv4Addr::UNSPECIFIED, |a| a.ip);
        let sequence = self.sequence;
        let (packet, target) = match protocol {
            Protocol::Sacn => (sacn_packet(route.universe, sequence, cid, data), route.destination.unwrap_or_else(|| sacn_multicast(route.universe))),
            _ => (artnet_packet(route.universe, sequence, data), route.destination.or_else(|| route.adapter.as_ref().map(|a| a.broadcast())).unwrap_or(Ipv4Addr::BROADCAST)),
        };
        let port = if protocol == Protocol::Sacn { SACN_PORT } else { ARTNET_PORT };
        let socket = self.socket(local).map_err(|e| format!("{local}: {e}"))?;
        socket.send_to(&packet, SocketAddrV4::new(target, port)).map(|_| ()).map_err(|e| format!("{target}: {e}"))
    }

    fn send_usb(&mut self, route: &Route, data: &[u8]) -> Result<(), String> {
        let device = route.usb.as_ref().ok_or("Pick a USB-DMX interface")?;
        let key = route_key(route);
        if !self.usb.contains_key(&key) {
            self.usb.insert(key.clone(), Usb::open(device)?);
        }
        self.usb.get_mut(&key).unwrap().send(data).map_err(|e| format!("{}: {e}", device.name))
    }
}

fn route_key(route: &Route) -> String {
    match (&route.protocol, &route.usb) {
        (Protocol::UsbDmx, Some(device)) => format!("usb {}", device.serial.clone().unwrap_or_else(|| device.port.clone())),
        _ => format!("net {}", route.universe),
    }
}

fn run(shared: Arc<Mutex<Shared>>) {
    let cid = cid();
    let mut links = Links::default();
    let blank = vec![0u8; UNIVERSE_SIZE as usize];
    loop {
        let started = Instant::now();
        let (routes, universes) = match shared.lock() {
            Ok(s) if s.stop => return,
            Ok(s) => (s.routes.clone(), s.universes.clone()),
            Err(_) => return,
        };
        let states: Vec<(u16, LinkState)> = routes.iter().map(|route| (route.universe, links.send(route, universes.get(&route.universe).unwrap_or(&blank), cid))).collect();
        links.sequence = links.sequence.wrapping_add(1).max(1);
        let in_use: Vec<String> = routes.iter().map(route_key).collect();
        links.usb.retain(|key, _| in_use.contains(key));
        if let Ok(mut s) = shared.lock() {
            s.states = states;
        }
        std::thread::sleep(PERIOD.saturating_sub(started.elapsed()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packets() {
        let data = vec![7u8; 512];
        let art = artnet_packet(1, 3, &data);
        assert_eq!(&art[..8], b"Art-Net\0");
        assert_eq!(art.len(), 18 + 512);
        assert_eq!((art[8], art[9], art[11], art[12], art[14], art[15]), (0x00, 0x50, 14, 3, 0, 0));
        assert_eq!((art[16], art[17]), (2, 0));
        let art = artnet_packet(300, 0, &data);
        assert_eq!((art[14], art[15]), (43, 1), "universe 300 is port address 299");

        let sacn = sacn_packet(2, 9, [1; 16], &data);
        assert_eq!(sacn.len(), 638);
        assert_eq!(&sacn[4..13], b"ASC-E1.17");
        assert_eq!((sacn[111], sacn[113], sacn[114]), (9, 0, 2));
        assert_eq!(sacn[125], 0, "start code");
        assert_eq!(sacn[126], 7);

        let length = |at: usize| (u16::from_be_bytes([sacn[at], sacn[at + 1]]) & 0x0fff) as usize;
        assert_eq!((length(16), length(38), length(115)), (638 - 16, 638 - 38, 638 - 115));
        assert_eq!(pro_message(6, &[0, 255]), vec![0x7e, 6, 2, 0, 0, 255, 0xe7]);
    }
}
