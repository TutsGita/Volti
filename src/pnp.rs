// SPDX-License-Identifier: AGPL-3.0-only
//! What Windows knows about connected devices, without opening any of them.
use crate::{string, wide};
use std::ptr::null;
use windows_sys::{
    core::GUID,
    Win32::Devices::{DeviceAndDriverInstallation::*, Properties::*},
};

/// Format and number of a property.
pub type Key = (u128, u32);

const INSTANCE: Key = (0x78c34fc8_104a_4aca_9ea4_524d52996e57, 256);
const CONTAINER: Key = (0x8c7ed206_3f8a_4827_b3ab_ae9e1faefc6c, 2);

fn key((format, pid): Key) -> DEVPROPKEY {
    DEVPROPKEY { fmtid: GUID::from_u128(format), pid }
}

/// Splits a list of texts that ends each one with a zero.
fn split(list: &[u16]) -> Vec<String> {
    list.split(|c| *c == 0).filter(|p| !p.is_empty()).map(String::from_utf16_lossy).collect()
}

/// Asks for the size and then for the list, which may grow between the two calls.
fn list(
    size: impl Fn(&mut u32) -> CONFIGRET,
    read: impl Fn(&mut [u16]) -> CONFIGRET,
) -> Vec<String> {
    for _ in 0..3 {
        let mut n = 0;
        if size(&mut n) != CR_SUCCESS || !(2..=1_048_576).contains(&n) {
            break;
        }
        let mut buffer = vec![0; n as usize];
        if read(&mut buffer) == CR_SUCCESS {
            return split(&buffer);
        }
    }
    vec![]
}

/// Paths of the HID interfaces, in capital letters.
pub fn hid_paths() -> Vec<String> {
    const HID: GUID = GUID::from_u128(0x4d1e55b2_f16f_11cf_88cb_001111000030);
    let mut paths = list(
        |n| unsafe { CM_Get_Device_Interface_List_SizeW(n, &HID, null(), 0) },
        |b| unsafe {
            CM_Get_Device_Interface_ListW(&HID, null(), b.as_mut_ptr(), b.len() as u32, 0)
        },
    );
    paths.iter_mut().for_each(|p| p.make_ascii_uppercase());
    paths
}

/// Connected devices whose id starts with `prefix`, with the id as Windows writes it.
pub fn present(prefix: &str) -> Vec<(String, u32)> {
    let flags = CM_GETIDLIST_FILTER_PRESENT;
    let all = list(
        |n| unsafe { CM_Get_Device_ID_List_SizeW(n, null(), flags) },
        |b| unsafe { CM_Get_Device_ID_ListW(null(), b.as_mut_ptr(), b.len() as u32, flags) },
    );
    all.into_iter()
        .filter(|id| id.get(..prefix.len()).is_some_and(|p| p.eq_ignore_ascii_case(prefix)))
        .filter_map(|id| {
            let node = locate(&id)?;
            let mut buffer = [0u16; 512];
            let n = buffer.len() as u32;
            let ok = unsafe { CM_Get_Device_IDW(node, buffer.as_mut_ptr(), n, 0) } == CR_SUCCESS;
            Some((if ok { string(&buffer) } else { id }, node))
        })
        .collect()
}

fn locate(id: &str) -> Option<u32> {
    let mut node = 0;
    let id = wide(id);
    let ok = unsafe { CM_Locate_DevNodeW(&mut node, id.as_ptr(), CM_LOCATE_DEVNODE_NORMAL) };
    (ok == CR_SUCCESS).then_some(node)
}

fn property(node: u32, k: Key) -> Option<(DEVPROPTYPE, Vec<u8>)> {
    let mut data = vec![0u8; 1024];
    let (mut kind, mut n) = (0, data.len() as u32);
    let k = key(k);
    let ok = unsafe { CM_Get_DevNode_PropertyW(node, &k, &mut kind, data.as_mut_ptr(), &mut n, 0) };
    data.truncate(n as usize);
    (ok == CR_SUCCESS).then_some((kind, data))
}

fn utf16(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect();
    string(&units)
}

pub fn byte(node: u32, key: Key) -> Option<u8> {
    match property(node, key)? {
        (DEVPROP_TYPE_BYTE | DEVPROP_TYPE_BOOLEAN, data) => data.first().copied(),
        _ => None,
    }
}

pub fn text(node: u32, key: Key) -> String {
    match property(node, key) {
        Some((DEVPROP_TYPE_STRING, data)) => utf16(&data).trim().into(),
        _ => String::new(),
    }
}

/// The same number in all the entries of one physical device. Zero when unknown.
pub fn container(node: u32) -> u128 {
    match property(node, CONTAINER) {
        Some((DEVPROP_TYPE_GUID, data)) => data.try_into().map_or(0, u128::from_ne_bytes),
        _ => 0,
    }
}

/// The container of the device behind an interface path.
pub fn container_of(path: &str) -> u128 {
    let mut data = vec![0u8; 1024];
    let (mut kind, mut n) = (0, data.len() as u32);
    let (path, k) = (wide(path), key(INSTANCE));
    let ok = unsafe {
        let data = data.as_mut_ptr();
        CM_Get_Device_Interface_PropertyW(path.as_ptr(), &k, &mut kind, data, &mut n, 0)
    };
    if ok != CR_SUCCESS || kind != DEVPROP_TYPE_STRING {
        return 0;
    }
    locate(&utf16(&data[..n as usize])).map_or(0, container)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every PC has these, so the calls can be checked anywhere.
    #[test]
    fn windows_answers() {
        let root = present("ACPI");
        assert!(!root.is_empty());
        assert!(root.iter().all(|(id, _)| id.to_uppercase().starts_with("ACPI")));
        assert!(present("NOTHING STARTS LIKE THIS").is_empty());
        assert!(hid_paths().iter().all(|p| p.starts_with(r"\\?\") && *p == p.to_ascii_uppercase()));
    }

    #[test]
    fn lists() {
        let text: Vec<u16> = "a\0bc\0\0".encode_utf16().collect();
        assert_eq!(split(&text), ["a", "bc"]);
    }
}
