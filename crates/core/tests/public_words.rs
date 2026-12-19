//! FAMILY §13: the repository describes what Datum Calc does and never names, compares with or copies a commercial
//! product. This test reads every text file in the repository and fails on the name of one, alone or as two or three
//! words together (as in an office suite's name). The names are kept as hashes (64-bit FNV-1a of the lower-case
//! words, joined by a space), so the list itself names nothing. A new name: add the hash of its lower-case words.
use std::path::Path;

const NAMES: [u64; 51] = [0x7aa0305bdb91f8ac, 0xb53da039dd8ab101, 0x7d1add72e0528898, 0x69483c125588d130, 0xe88d1d954f3ec987, 0xde3ebe0e03117749, 0x3443b04df7e28897, 0xdf04d875224ce76b, 0x559416e9c3adef7f, 0x9b6a853a440572aa, 0xed46eacd68264443, 0x8c735c72d6e7e616, 0xde61667e089989cd, 0x79d289acd6ee0d69, 0x8b40bb1909091a44, 0xd81fcf27d1a59cef, 0x50c44413c8d5ae52, 0x375a952817412987, 0x7f7a754786a664b8, 0xa113d2745d706ce3, 0xf47fa4677ff217eb, 0xb77a91ac8f12db6c, 0x33b693214460f7dc, 0x3f8a14c547863e8e, 0xe08783bc09b8388f, 0x37ba1c15697da08e, 0xe9a9998e7d690b4d, 0x30a24aa5bd6d80db, 0x4be8f9211fb5683f, 0xf3d53cbffb2f2a38, 0xcb05cb5dded664ae, 0xb01ffbb65d42c05a, 0x4077dd09f528dcb9, 0x55fa8d1af2bb67d5, 0x98f0d2e367bfb549, 0x40d26d1f2d3aaff6, 0xa963c1f94b531d25, 0xbebd97ffd39dac5b, 0xfdad2dea48dc6a39, 0xddbb3577c1c21544, 0xee8995ad45d25ca4, 0xaf4e50efba462924, 0x6ae29990918775d9, 0xedd1a448c263561c, 0x5e909e9ae04dd1d8, 0x284aecf2ce97800f, 0x64128ffffb4a2754, 0xea83a10dddbdcfc5, 0xcc6d2cfd90e5ead7, 0x112cb9345cafce3a, 0xafd8b14245c49033];
/// The one place a name must stay: the Windows registry path the installer smoke test reads.
const EXEMPT: [(&str, u64); 1] = [("tests_win/smoke.ps1", 0x375a952817412987)];

fn fnv(s: &str) -> u64 { s.bytes().fold(0xcbf29ce484222325, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3)) }

fn walk(dir: &Path, root: &Path, found: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let p = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        // A link is not followed (it may lead out of the repository, or round in a loop).
        let Ok(kind) = e.file_type() else { continue };
        if kind.is_symlink() { continue; }
        if kind.is_dir() {
            if ![".git", "target", "node_modules", "dist"].contains(&name.as_str()) { walk(&p, root, found); }
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&p) else { continue }; // pictures and other binary files
        let rel = p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
        let words: Vec<String> = text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(|w| w.to_lowercase()).collect();
        for i in 0..words.len() {
            for n in 1..=3.min(words.len() - i) {
                let h = fnv(&words[i..i + n].join(" "));
                if NAMES.contains(&h) && !EXEMPT.contains(&(rel.as_str(), h)) { found.push(format!("{rel}: “{}”", words[i..i + n].join(" "))); }
            }
        }
    }
}

#[test]
fn no_commercial_product_names() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap();
    let mut found = vec![];
    walk(&root, &root, &mut found);
    assert!(found.is_empty(), "Commercial product names in the repository (FAMILY §13):\n{}", found.join("\n"));
}
