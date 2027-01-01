// SPDX-License-Identifier: AGPL-3.0-only
//! Icon, manifest and version of the program, written as an AMD64 COFF resource object so that
//! no external resource compiler is needed.
use std::{env, fs, path::PathBuf};

fn number(b: &[u8], at: usize) -> usize {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap()) as usize
}
fn put(b: &mut [u8], at: usize, v: usize) {
    b[at..at + 4].copy_from_slice(&(v as u32).to_le_bytes())
}
fn directory(data: &mut Vec<u8>, entries: usize) -> usize {
    let at = data.len();
    data.resize(at + 16 + entries * 8, 0);
    data[at + 14..at + 16].copy_from_slice(&(entries as u16).to_le_bytes());
    at
}

/// One node of a VS_VERSIONINFO tree.
fn node(key: &str, value: &[u8], text: bool, children: &[Vec<u8>]) -> Vec<u8> {
    let align = |b: &mut Vec<u8>| b.resize(b.len().div_ceil(4) * 4, 0);
    let mut b = vec![0; 6];
    b.extend(key.encode_utf16().chain([0]).flat_map(u16::to_le_bytes));
    align(&mut b);
    b.extend(value);
    for c in children {
        align(&mut b);
        b.extend(c);
    }
    let size = b.len() as u16;
    let units = value.len() / if text { 2 } else { 1 };
    b[..2].copy_from_slice(&size.to_le_bytes());
    b[2..4].copy_from_slice(&(units as u16).to_le_bytes());
    b[4] = text as u8;
    b
}

/// Windows shows FileDescription in notifications, Task Manager and the startup list.
fn version() -> Vec<u8> {
    let version = env::var("CARGO_PKG_VERSION").unwrap();
    let part = |i: usize| version.split('.').nth(i).unwrap().parse::<u32>().unwrap();
    let (high, low) = (part(0) << 16 | part(1), part(2) << 16);
    let mut fixed = vec![];
    for v in [0xFEEF04BD, 0x10000, high, low, high, low, 0x3F, 0, 0x40004, 1, 0, 0, 0u32] {
        fixed.extend(v.to_le_bytes());
    }
    let strings: Vec<Vec<u8>> = [
        ("FileDescription", "Volti"),
        ("FileVersion", &version),
        ("LegalCopyright", "AGPL-3.0-only"),
        ("OriginalFilename", "Volti.exe"),
        ("ProductName", "Volti"),
        ("ProductVersion", &version),
    ]
    .iter()
    .map(|(k, v)| {
        let v: Vec<u8> = v.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
        node(k, &v, true, &[])
    })
    .collect();
    // Brazilian Portuguese (0416), Unicode (04B0).
    let table = node("StringFileInfo", &[], true, &[node("041604B0", &[], true, &strings)]);
    let language = node("Translation", &[0x16, 0x04, 0xB0, 0x04], false, &[]);
    let file = node("VarFileInfo", &[], true, &[language]);
    node("VS_VERSION_INFO", &fixed, false, &[table, file])
}

fn main() {
    for f in ["build.rs", "assets/Volti.ico", "assets/app.manifest"] {
        println!("cargo:rerun-if-changed={f}");
    }
    assert_eq!(env::var("CARGO_CFG_TARGET_ARCH").unwrap(), "x86_64", "Windows x64 only");
    let ico = fs::read("assets/Volti.ico").unwrap();
    let count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
    let mut group = ico[..6].to_vec();
    let mut images = vec![];
    for k in 0..count {
        let at = 6 + 16 * k;
        let (size, offset) = (number(&ico, at + 8), number(&ico, at + 12));
        group.extend(&ico[at..at + 12]);
        group.extend(((k + 1) as u16).to_le_bytes());
        images.push(ico[offset..offset + size].to_vec());
    }
    let kinds = [
        (3, images),
        (14, vec![group]),
        (16, vec![version()]),
        (24, vec![fs::read("assets/app.manifest").unwrap()]),
    ];
    let (mut section, mut relocations, mut raw) = (vec![], vec![], vec![]);
    directory(&mut section, kinds.len());
    for (i, (kind, items)) in kinds.into_iter().enumerate() {
        let sub = directory(&mut section, items.len());
        put(&mut section, 16 + i * 8, kind);
        put(&mut section, 20 + i * 8, 0x80000000 | sub);
        for (j, blob) in items.into_iter().enumerate() {
            let language = directory(&mut section, 1);
            put(&mut section, sub + 16 + j * 8, j + 1);
            put(&mut section, sub + 20 + j * 8, 0x80000000 | language);
            let entry = section.len();
            section.resize(entry + 16, 0);
            put(&mut section, language + 20, entry);
            put(&mut section, entry + 4, blob.len());
            raw.push((entry, blob));
        }
    }
    for (entry, blob) in raw {
        let at = section.len();
        put(&mut section, entry, at);
        section.extend(blob);
        section.resize(section.len().div_ceil(4) * 4, 0);
        relocations.extend((entry as u32).to_le_bytes());
        relocations.extend([0, 0, 0, 0, 3, 0]);
    }
    let mut object = vec![0u8; 60];
    put(&mut object, 0, 0x18664);
    put(&mut object, 8, 60 + section.len() + relocations.len());
    put(&mut object, 12, 1);
    object[20..25].copy_from_slice(b".rsrc");
    put(&mut object, 36, section.len());
    put(&mut object, 40, 60);
    put(&mut object, 44, 60 + section.len());
    put(&mut object, 52, relocations.len() / 10);
    put(&mut object, 56, 0x40300040);
    object.extend(section);
    object.extend(relocations);
    object.extend(b".rsrc\0\0\0");
    object.extend([0, 0, 0, 0, 1, 0, 0, 0, 3, 0, 4, 0, 0, 0]);
    let path = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("volti-res.obj");
    fs::write(&path, object).unwrap();
    println!("cargo:rustc-link-arg-bins={}", path.display());
    // Libraries of Windows come only from System32, never from the folder of the program.
    if env::var("CARGO_CFG_TARGET_ENV").unwrap() == "msvc" {
        println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
    }
}
