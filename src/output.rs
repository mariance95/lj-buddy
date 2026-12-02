use std::net::Ipv4Addr;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Protocol {
    ArtNet,
    Sacn,
    UsbDmx,
}

impl Protocol {
    pub fn name(self) -> &'static str {
        match self {
            Protocol::ArtNet => "Art-Net",
            Protocol::Sacn => "sACN",
            Protocol::UsbDmx => "USB-DMX",
        }
    }

    pub fn next(self) -> Protocol {
        match self {
            Protocol::ArtNet => Protocol::Sacn,
            Protocol::Sacn => Protocol::UsbDmx,
            Protocol::UsbDmx => Protocol::ArtNet,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct UsbDevice {
    pub port: String,
    pub name: String,
    pub serial: Option<String>,
    pub dmx: bool,
}

impl UsbDevice {
    pub fn same_device(&self, other: &UsbDevice) -> bool {
        match (&self.serial, &other.serial) {
            (Some(a), Some(b)) => a == b,
            _ => self.port == other.port,
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
const FTDI_VENDOR: u16 = 0x0403;

#[cfg(target_arch = "wasm32")]
pub fn usb_devices() -> Vec<UsbDevice> {
    Vec::new()
}

#[cfg(target_arch = "wasm32")]
pub fn adapters() -> Vec<Adapter> {
    Vec::new()
}

#[cfg(not(target_arch = "wasm32"))]
pub fn usb_devices() -> Vec<UsbDevice> {
    let mut found: Vec<UsbDevice> = serialport::available_ports()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|port| match port.port_type {
            serialport::SerialPortType::UsbPort(info) => {
                let label = info.product.clone().or(info.manufacturer.clone()).unwrap_or_else(|| format!("USB {:04x}:{:04x}", info.vid, info.pid));
                let dmx = info.vid == FTDI_VENDOR || label.to_ascii_uppercase().contains("DMX");
                Some(UsbDevice { port: port.port_name, name: label, serial: info.serial_number, dmx })
            }
            _ => None,
        })
        .collect();
    found.sort_by_key(|d| (!d.dmx, d.port.clone()));
    found
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Adapter {
    pub name: String,
    pub ip: Ipv4Addr,
    pub netmask: Ipv4Addr,
}

impl Adapter {
    pub fn broadcast(&self) -> Ipv4Addr {
        Ipv4Addr::from(u32::from(self.ip) | !u32::from(self.netmask))
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn adapters() -> Vec<Adapter> {
    let mut found: Vec<Adapter> = if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|interface| match interface.addr {
            if_addrs::IfAddr::V4(v4) => Some(Adapter { name: interface.name, ip: v4.ip, netmask: v4.netmask }),
            _ => None,
        })
        .collect();
    found.sort_by_key(|a| (a.ip.is_loopback(), a.ip));
    found
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Route {
    pub universe: u16,
    pub protocol: Protocol,
    pub adapter: Option<Adapter>,
    pub destination: Option<Ipv4Addr>,
    #[serde(default)]
    pub usb: Option<UsbDevice>,
}

impl Route {
    pub fn new(universe: u16, adapter: Option<Adapter>) -> Self {
        Self { universe, protocol: Protocol::ArtNet, adapter, destination: None, usb: None }
    }

    pub fn destination_label(&self) -> String {
        match (self.destination, self.protocol) {
            (_, Protocol::UsbDmx) => "Direct to the interface".into(),
            (Some(ip), _) => ip.to_string(),
            (None, Protocol::Sacn) => format!("Multicast {}", sacn_multicast(self.universe)),
            (None, Protocol::ArtNet) => match &self.adapter {
                Some(adapter) => format!("Broadcast {}", adapter.broadcast()),
                None => "Broadcast".into(),
            },
        }
    }
}

pub fn sacn_multicast(universe: u16) -> Ipv4Addr {
    let [high, low] = universe.to_be_bytes();
    Ipv4Addr::new(239, 255, high, low)
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Output {
    pub routes: Vec<Route>,
}

impl Output {
    pub fn add(&mut self, adapter: Option<Adapter>) -> u16 {
        let universe = self.next_universe();
        self.routes.push(Route::new(universe, adapter));
        universe
    }

    fn next_universe(&self) -> u16 {
        let mut universe = 1;
        while self.routes.iter().any(|r| r.universe == universe) {
            universe += 1;
        }
        universe
    }

    pub fn set_universe(&mut self, index: usize, universe: u16) -> Result<(), String> {
        if universe == 0 {
            return Err("Universes start at 1".into());
        }
        if self.routes.iter().enumerate().any(|(i, r)| i != index && r.universe == universe) {
            return Err(format!("Universe {universe} already has an output"));
        }
        self.routes[index].universe = universe;
        Ok(())
    }

    pub fn unrouted(&self, used: &[u16]) -> Vec<u16> {
        used.iter().copied().filter(|u| !self.routes.iter().any(|r| r.universe == *u)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn adapter() -> Adapter {
        Adapter { name: "Ethernet".into(), ip: Ipv4Addr::new(192, 168, 1, 20), netmask: Ipv4Addr::new(255, 255, 255, 0) }
    }

    #[test]
    fn universes_are_unique_and_unlimited() {
        let mut output = Output::default();
        for _ in 0..40 {
            output.add(Some(adapter()));
        }
        assert_eq!(output.routes.last().unwrap().universe, 40);
        assert!(output.set_universe(0, 2).is_err());
        assert!(output.set_universe(0, 0).is_err());
        output.set_universe(0, 1000).unwrap();
        assert_eq!(output.add(None), 1);
        assert_eq!(output.unrouted(&[1, 2, 41, 999]), vec![41, 999]);
    }

    #[test]
    fn default_destinations() {
        let mut route = Route { protocol: Protocol::Sacn, ..Route::new(300, Some(adapter())) };
        assert_eq!(route.destination_label(), "Multicast 239.255.1.44");
        route.protocol = Protocol::ArtNet;
        assert_eq!(route.destination_label(), "Broadcast 192.168.1.255");
        route.destination = Some(Ipv4Addr::new(10, 0, 0, 7));
        assert_eq!(route.destination_label(), "10.0.0.7");
    }

    #[test]
    fn usb_devices_match_by_serial_then_port() {
        let device = |port: &str, serial: Option<&str>| UsbDevice { port: port.into(), name: "DMX USB PRO".into(), serial: serial.map(Into::into), dmx: true };
        assert!(device("COM3", Some("EN1")).same_device(&device("COM7", Some("EN1"))));
        assert!(!device("COM3", Some("EN1")).same_device(&device("COM3", Some("EN2"))));
        assert!(device("COM3", None).same_device(&device("COM3", Some("EN2"))));
        assert_eq!(Protocol::Sacn.next(), Protocol::UsbDmx);
        assert_eq!(Protocol::UsbDmx.next(), Protocol::ArtNet);
        let _ = usb_devices();
    }

    #[test]
    fn lists_local_adapters() {
        assert!(adapters().iter().any(|a| a.ip.is_loopback()));
    }
}
