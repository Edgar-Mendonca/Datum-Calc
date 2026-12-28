//! The calc packs: ready, referenced sheets embedded in the program (File › New from pack).
//! Each is a .dcalc file in `crates/core/packs`, and each is also a test (`tests::packs`).
use crate::sheet::Sheet;
use serde::Serialize;

pub struct Pack { pub id: &'static str, pub json: &'static str }

pub static PACKS: [Pack; 39] = [
    Pack { id: "pump-power", json: include_str!("../packs/pump-power.dcalc") },
    Pack { id: "npsh", json: include_str!("../packs/npsh.dcalc") },
    Pack { id: "pipe-dp", json: include_str!("../packs/pipe-dp.dcalc") },
    Pack { id: "operating-point", json: include_str!("../packs/operating-point.dcalc") },
    Pack { id: "compressor", json: include_str!("../packs/compressor.dcalc") },
    Pack { id: "hx-lmtd", json: include_str!("../packs/hx-lmtd.dcalc") },
    Pack { id: "pressure-vessel", json: include_str!("../packs/pressure-vessel.dcalc") },
    Pack { id: "beams", json: include_str!("../packs/beams.dcalc") },
    Pack { id: "bolt", json: include_str!("../packs/bolt.dcalc") },
    Pack { id: "motor", json: include_str!("../packs/motor.dcalc") },
    Pack { id: "shaft", json: include_str!("../packs/shaft.dcalc") },
    Pack { id: "tank", json: include_str!("../packs/tank.dcalc") },
    Pack { id: "thermal-expansion", json: include_str!("../packs/thermal-expansion.dcalc") },
    Pack { id: "pipe-wall", json: include_str!("../packs/pipe-wall.dcalc") },
    Pack { id: "column", json: include_str!("../packs/column.dcalc") },
    Pack { id: "cable-drop", json: include_str!("../packs/cable-drop.dcalc") },
    Pack { id: "ac-circuit", json: include_str!("../packs/ac-circuit.dcalc") },
    Pack { id: "insulated-pipe", json: include_str!("../packs/insulated-pipe.dcalc") },
    Pack { id: "fillet-weld", json: include_str!("../packs/fillet-weld.dcalc") },
    Pack { id: "rc-filter", json: include_str!("../packs/rc-filter.dcalc") },
    Pack { id: "flange-bolts", json: include_str!("../packs/flange-bolts.dcalc") },
    Pack { id: "tank-heating", json: include_str!("../packs/tank-heating.dcalc") },
    Pack { id: "three-phase", json: include_str!("../packs/three-phase.dcalc") },
    Pack { id: "spring", json: include_str!("../packs/spring.dcalc") },
    Pack { id: "belt-drive", json: include_str!("../packs/belt-drive.dcalc") },
    Pack { id: "parallel-pipes", json: include_str!("../packs/parallel-pipes.dcalc") },
    Pack { id: "pipe-regimes", json: include_str!("../packs/pipe-regimes.dcalc") },
    Pack { id: "rankine", json: include_str!("../packs/rankine.dcalc") },
    Pack { id: "pump-test", json: include_str!("../packs/pump-test.dcalc") },
    Pack { id: "tank-drain", json: include_str!("../packs/tank-drain.dcalc") },
    Pack { id: "speed-control", json: include_str!("../packs/speed-control.dcalc") },
    Pack { id: "harmonics", json: include_str!("../packs/harmonics.dcalc") },
    Pack { id: "orifice-meter", json: include_str!("../packs/orifice-meter.dcalc") },
    Pack { id: "double-pipe", json: include_str!("../packs/double-pipe.dcalc") },
    Pack { id: "short-circuit", json: include_str!("../packs/short-circuit.dcalc") },
    Pack { id: "shaft-fatigue", json: include_str!("../packs/shaft-fatigue.dcalc") },
    Pack { id: "ahu-coil", json: include_str!("../packs/ahu-coil.dcalc") },
    Pack { id: "box-beam", json: include_str!("../packs/box-beam.dcalc") },
    Pack { id: "compressor-datasheet", json: include_str!("../packs/compressor-datasheet.dcalc") },
];

/// A pack card for File › New from pack.
#[derive(Serialize)]
pub struct Card { pub id: &'static str, pub name: String, pub field: String, pub desc: String, pub checks: usize, pub regions: usize, pub scope: String, pub preliminary: bool }

/// The Getting Started sheet (Help › Getting Started, File › Home): it teaches the app by example.
pub static GETTING_STARTED: Pack = Pack { id: "getting-started", json: include_str!("../packs/getting-started.dcalc") };

pub fn sheet(id: &str) -> Option<Sheet> {
    PACKS.iter().chain(std::iter::once(&GETTING_STARTED)).find(|p| p.id == id).and_then(|p| Sheet::from_json(p.json).ok())
}

pub fn cards() -> Vec<Card> {
    PACKS.iter().filter_map(|p| {
        let s = Sheet::from_json(p.json).ok()?;
        let pk = &s.ui["pack"];
        let txt = |k: &str| pk[k].as_str().unwrap_or("").to_string();
        // The pack's scope block (0.2.35): what it covers, for the card; whether it is a preliminary calculation.
        let scope = s.regions.iter().find(|r| r.style == "scope").map(|r| r.text.clone()).unwrap_or_default();
        let preliminary = scope.contains("Preliminary calculation");
        Some(Card { id: p.id, name: s.name.clone(), field: txt("field"), desc: txt("desc"), checks: s.regions.iter().filter(|r| r.kind == crate::Kind::Check).count(), regions: s.regions.len(), scope, preliminary })
    }).collect()
}
