//! Datum Calc core: everything except the window. No UI or OS code lives here.
pub mod cli;
pub mod docx;
pub mod dynsys;
pub mod signal;
pub mod pipeflow;
pub mod heat;
pub mod electrical;
pub mod mechanical;
pub mod hvac;
pub mod numeric;
pub mod stats;
pub mod contour;
pub mod slider;
pub mod xlsx;
pub mod calculus;
pub mod optim;
pub mod eval;
pub mod fluids;
pub mod latex;
pub mod materials;
pub mod ode;
pub mod omml;
pub mod packs;
pub mod parse;
pub mod prog;
pub mod propfn;
pub mod sheet;
pub mod solve;
pub mod sym;
pub mod tabin;
pub mod units;

/// A function's signature and what it gives.
pub type Func = (&'static str, &'static str);
/// Every function by field, in the order an engineer looks for them (the Functions pane, 0.2.24).
pub fn function_groups() -> Vec<(&'static str, &'static [Func])> {
    vec![("Maths", &eval::FUNCTIONS), ("Interpolation and eigenvalues", &numeric::FUNCTIONS), ("Statistics", &stats::FUNCTIONS), ("Calculus", &calculus::FUNCTIONS), ("Water, steam and gases", &eval::FLUID_FUNCTIONS), ("Flow", &pipeflow::FUNCTIONS), ("Heat", &heat::FUNCTIONS),
        ("Electrical", &electrical::FUNCTIONS), ("Mechanical", &mechanical::FUNCTIONS), ("HVAC", &hvac::FUNCTIONS), ("Signals", &signal::FUNCTIONS), ("Dynamics", &dynsys::FUNCTIONS)]
}

pub use sheet::{Doc, Kind, Op, Region, Sheet};

#[cfg(test)]
mod hardening;
#[cfg(test)]
mod tests;
