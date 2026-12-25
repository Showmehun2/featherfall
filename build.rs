//! Puts the galaxy feather icon into `featherfall.exe`, as resource 1. The Microsoft linker takes compiled resources
//! (`.res`) as they are, so no resource compiler or extra library is needed.

use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=assets/featherfall.ico");
    println!("cargo:rerun-if-changed=assets/icons");
    println!("cargo:rerun-if-changed=build.rs");
    let target = |name: &str| std::env::var(name).unwrap_or_default();
    if target("CARGO_CFG_TARGET_OS") != "windows" || target("CARGO_CFG_TARGET_ENV") != "msvc" {
        return;
    }
    // In the order of `APP_ICONS` in src/model.rs: resource 1, 2, 3 and so on.
    let icons: Vec<Vec<u8>> = [
        "featherfall",
        "icons/moon",
        "icons/ring",
        "icons/comet",
        "icons/cloud",
        "icons/aurora",
        "icons/sunset",
    ]
    .iter()
    .map(|name| std::fs::read(format!("assets/{name}.ico")).expect(name))
    .collect();
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR")).join("icon.res");
    std::fs::write(&out, resources(&icons)).expect("write icon.res");
    println!("cargo:rustc-link-arg-bins={}", out.display());
}

/// The icon files as one compiled resource file: an `RT_ICON` for each picture, and for each
/// file the `RT_GROUP_ICON` that lists its pictures, numbered from 1.
fn resources(icons: &[Vec<u8>]) -> Vec<u8> {
    let mut out = Vec::new();
    // A resource file starts with an empty entry.
    entry(&mut out, 0, 0, &[]);
    let mut picture = 0;
    for (number, ico) in (1..).zip(icons) {
        let u16_at = |i: usize| u16::from_le_bytes([ico[i], ico[i + 1]]);
        let u32_at = |i: usize| u32::from_le_bytes(ico[i..i + 4].try_into().expect("four bytes"));
        let mut group = ico[0..6].to_vec();
        for n in 0..u16_at(4) {
            let at = 6 + 16 * usize::from(n);
            let (size, offset) = (u32_at(at + 8) as usize, u32_at(at + 12) as usize);
            picture += 1;
            entry(&mut out, 3, picture, &ico[offset..offset + size]);
            group.extend_from_slice(&ico[at..at + 12]);
            group.extend_from_slice(&picture.to_le_bytes());
        }
        entry(&mut out, 14, number, &group);
    }
    out
}

/// One resource: its header (type and name as numbers), then its bytes.
fn entry(out: &mut Vec<u8>, kind: u16, name: u16, data: &[u8]) {
    let empty = kind == 0;
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(&32u32.to_le_bytes());
    for value in [0xffff, kind, 0xffff, name] {
        out.extend_from_slice(&value.to_le_bytes());
    }
    out.extend_from_slice(&0u32.to_le_bytes()); // data version
    out.extend_from_slice(&(if empty { 0u16 } else { 0x1030 }).to_le_bytes());
    out.extend_from_slice(&(if empty { 0u16 } else { 0x0409 }).to_le_bytes()); // English
    out.extend_from_slice(&[0; 8]); // version, characteristics
    out.extend_from_slice(data);
    while !out.len().is_multiple_of(4) {
        out.push(0);
    }
}
