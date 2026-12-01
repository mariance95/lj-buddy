use std::net::Ipv4Addr;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Protocol {
    ArtNet,
    Sacn,
}

impl Protocol {
    pub fn name(self) -> &'static str {
        match self {
            Protocol::ArtNet => "Art-Net",
            Protocol::Sacn => "sACN",
        }
    }

    pub fn other(self) -> Protocol {
        match self {
            Protocol::ArtNet => Protocol::Sacn,
            Protocol::Sacn => Protocol::ArtNet,
        }
    }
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
}

impl Route {
    pub fn destination_label(&self) -> String {
        match (self.destination, self.protocol) {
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
        self.routes.push(Route { universe, protocol: Protocol::ArtNet, adapter, destination: None });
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
        let mut route = Route { universe: 300, protocol: Protocol::Sacn, adapter: Some(adapter()), destination: None };
        assert_eq!(route.destination_label(), "Multicast 239.255.1.44");
        route.protocol = Protocol::ArtNet;
        assert_eq!(route.destination_label(), "Broadcast 192.168.1.255");
        route.destination = Some(Ipv4Addr::new(10, 0, 0, 7));
        assert_eq!(route.destination_label(), "10.0.0.7");
    }

    #[test]
    fn lists_local_adapters() {
        assert!(adapters().iter().any(|a| a.ip.is_loopback()));
    }
}
