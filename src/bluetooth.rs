// SPDX-License-Identifier: AGPL-3.0-only
//! Levels that Windows itself keeps for Bluetooth devices.
use crate::{
    battery::Kind,
    names,
    pnp::{self, Key},
};

const BATTERY: Key = (0x104ea319_6ee2_4701_bd47_8ddbf425bbe5, 2);
const NAME: Key = (0xa45c254e_df1c_4efd_8020_67d146a850e0, 14);
const CONNECTED: Key = (0x83da6326_97a6_4088_9453_a1923f573b29, 15);

/// One of the several entries Windows creates for a Bluetooth device.
pub struct Node {
    pub id: String,
    /// The same number in all the entries of a device.
    pub container: u128,
    pub name: String,
    pub battery: Option<u8>,
    pub connected: Option<bool>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Found {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    pub percent: u8,
}

/// Joins the entries of each device and leaves out what is not connected: Windows keeps showing
/// the last level of a headset that was switched off hours ago.
pub fn group(nodes: &[Node]) -> Vec<Found> {
    let charged = |n: &&Node| n.battery.is_some_and(|b| b <= 100);
    let low_energy = |n: &Node| n.id.starts_with("BTHLE");
    let mut found = vec![];
    for (i, node) in nodes.iter().enumerate().filter(|(_, n)| charged(n)) {
        let alone = node.container == 0;
        let same = |n: &&Node| !alone && n.container == node.container || std::ptr::eq(*n, node);
        let entries: Vec<&Node> = nodes.iter().filter(same).collect();
        // The hands-free profile tells steps of ten; low energy tells the exact percentage.
        let best = entries.iter().filter(|n| charged(n)).max_by_key(|n| low_energy(n));
        let first = nodes.iter().position(|n| same(&n) && charged(&n)) == Some(i);
        let connected = entries.iter().filter_map(|n| n.connected).collect::<Vec<_>>();
        let off = !connected.is_empty() && !connected.contains(&true);
        let Some(best) = best.filter(|_| first && !off) else { continue };
        let named = |n: &&&Node| !n.name.is_empty();
        let device = entries.iter().filter(named).find(|n| n.id.contains(r"\DEV_"));
        let name = device.or(entries.iter().find(named)).map_or("", |n| &n.name);
        let plays = ["{0000110B", "{0000111E", "{0000111F", "BTHHFENUM"];
        let audio = entries.iter().any(|n| plays.iter().any(|p| n.id.to_uppercase().contains(p)));
        let kind = match names::kind(name) {
            Kind::Other if audio => Kind::Headset,
            kind => kind,
        };
        found.push(Found {
            id: best.id.clone(),
            name: name.into(),
            kind,
            percent: best.battery.unwrap_or_default(),
        });
    }
    found
}

pub fn scan() -> Vec<Found> {
    let nodes: Vec<Node> = pnp::present("BTH")
        .into_iter()
        .map(|(id, node)| Node {
            container: pnp::container(node),
            name: pnp::text(node, NAME),
            battery: pnp::byte(node, BATTERY),
            connected: pnp::byte(node, CONNECTED).map(|v| v != 0),
            id,
        })
        .collect();
    group(&nodes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(id: &str, container: u128, name: &str) -> Node {
        Node { id: id.into(), container, name: name.into(), battery: None, connected: None }
    }
    const HANDS_FREE: &str = r"BTHENUM\{0000111E-0000-1000-8000-00805F9B34FB}_VID&1\7&0&0";

    #[test]
    fn a_headset_shows_once_with_its_own_name() {
        let mut device = node(r"BTHENUM\DEV_0011\7&0", 1, "WH-1000XM4");
        device.connected = Some(true);
        let mut voice = node(HANDS_FREE, 1, "WH-1000XM4 Hands-Free AG");
        voice.battery = Some(70);
        let found = group(&[voice, device]);
        let expected = Found {
            id: HANDS_FREE.into(),
            name: "WH-1000XM4".into(),
            kind: Kind::Headset,
            percent: 70,
        };
        assert_eq!(found, [expected]);
    }

    #[test]
    fn a_disconnected_device_does_not_show() {
        let mut device = node(r"BTHENUM\DEV_0011\7&0", 1, "WH-1000XM4");
        device.connected = Some(false);
        let mut voice = node(HANDS_FREE, 1, "WH-1000XM4 Hands-Free AG");
        voice.battery = Some(70);
        assert_eq!(group(&[device, voice]), []);
    }

    #[test]
    fn low_energy_level_is_the_precise_one() {
        let mut voice = node(HANDS_FREE, 1, "Fone");
        voice.battery = Some(70);
        let mut low_energy = node(r"BTHLE\DEV_0011\7&0", 1, "Galaxy Buds2 Pro");
        low_energy.battery = Some(64);
        let found = group(&[voice, low_energy]);
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].percent, found[0].kind), (64, Kind::Earbuds));
        assert_eq!(found[0].name, "Galaxy Buds2 Pro");
    }

    #[test]
    fn devices_stay_apart_and_bad_levels_stay_out() {
        let mut list = vec![
            node(r"BTHLE\DEV_1\1", 1, "Keychron K2"),
            node(r"BTHLE\DEV_2\1", 2, "MX Master 3"),
            node(r"BTHLE\DEV_3\1", 3, "Sensor"),
            node(r"BTHLE\DEV_4\1", 4, "Silent"),
            node(r"BTHLE\DEV_5\1", 0, "No container"),
            node(r"BTHLE\DEV_6\1", 0, "No container"),
        ];
        for (i, level) in [(0, 55), (1, 0), (2, 101), (4, 10), (5, 20)] {
            list[i].battery = Some(level);
        }
        let levels: Vec<u8> = group(&list).iter().map(|f| f.percent).collect();
        assert_eq!(levels, [55, 0, 10, 20]);
    }

    #[test]
    fn a_device_without_a_name_uses_any_name_it_has() {
        let mut voice = node(HANDS_FREE, 1, "Hands-Free");
        voice.battery = Some(30);
        let found = group(&[node(r"BTHENUM\DEV_0011\7&0", 1, ""), voice]);
        assert_eq!((found[0].name.as_str(), found[0].kind), ("Hands-Free", Kind::Headset));
    }
}
