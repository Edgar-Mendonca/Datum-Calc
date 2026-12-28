//! Units: dimensions, the unit table, unit expressions such as `kN*m`, `m^3/h` or `W/(m^2*K)`,
//! and the choice of unit a result is shown in.
//!
//! Every value is held in SI base units with a dimension vector. Angle is a soft tag: it is kept so
//! results can be shown in rad/s or rpm, but it never makes two values incompatible (an angle is a
//! ratio). Temperatures given in °C or °F are absolute (held in kelvin, `abs`); their differences are
//! plain kelvin, so 20 °C − 10 °C = 10 K and a rise of 10 K reads as 10 Δ°C or 18 Δ°F.

/// Exponents of length, mass, time, temperature, current, amount, luminous intensity, angle.
pub type Dim = [i8; 8];
pub const NONE: Dim = [0; 8];
#[allow(clippy::too_many_arguments)]
const fn d(l: i8, m: i8, t: i8, k: i8, a: i8, n: i8, j: i8, ang: i8) -> Dim { [l, m, t, k, a, n, j, ang] }
pub const TEMP: Dim = d(0, 0, 0, 1, 0, 0, 0, 0);
pub const ANGLE: Dim = d(0, 0, 0, 0, 0, 0, 0, 1);

/// Same dimensions, ignoring the angle tag.
pub fn same(a: &Dim, b: &Dim) -> bool { a[..7] == b[..7] }
pub fn mul(a: &Dim, b: &Dim) -> Dim { std::array::from_fn(|i| a[i].saturating_add(b[i])) }
pub fn div(a: &Dim, b: &Dim) -> Dim { std::array::from_fn(|i| a[i].saturating_sub(b[i])) }
pub fn pow(a: &Dim, n: i8) -> Dim { std::array::from_fn(|i| a[i].saturating_mul(n)) }
pub fn is_none(a: &Dim) -> bool { a[..7] == [0; 7] }

/// A unit: its symbol, its factor to SI and its dimension. `offset` is added after the factor for
/// absolute temperatures (°C: K = °C + 273.15).
#[derive(Debug, Clone, Copy)]
pub struct Unit { pub sym: &'static str, pub factor: f64, pub dim: Dim, pub offset: f64, pub name: &'static str, pub group: &'static str }

const L: Dim = d(1, 0, 0, 0, 0, 0, 0, 0);
const M: Dim = d(0, 1, 0, 0, 0, 0, 0, 0);
const T: Dim = d(0, 0, 1, 0, 0, 0, 0, 0);
const I: Dim = d(0, 0, 0, 0, 1, 0, 0, 0);
const N_: Dim = d(0, 0, 0, 0, 0, 1, 0, 0);
const J_: Dim = d(0, 0, 0, 0, 0, 0, 1, 0);
const AREA: Dim = d(2, 0, 0, 0, 0, 0, 0, 0);
const VOL: Dim = d(3, 0, 0, 0, 0, 0, 0, 0);
const FORCE: Dim = d(1, 1, -2, 0, 0, 0, 0, 0);
const PRESS: Dim = d(-1, 1, -2, 0, 0, 0, 0, 0);
const ENERGY: Dim = d(2, 1, -2, 0, 0, 0, 0, 0);
const POWER: Dim = d(2, 1, -3, 0, 0, 0, 0, 0);
const FREQ: Dim = d(0, 0, -1, 0, 0, 0, 0, 0);
const ANGVEL: Dim = d(0, 0, -1, 0, 0, 0, 0, 1);
const SPEED: Dim = d(1, 0, -1, 0, 0, 0, 0, 0);
const FLOW: Dim = d(3, 0, -1, 0, 0, 0, 0, 0);
const MFLOW: Dim = d(0, 1, -1, 0, 0, 0, 0, 0);
const DVISC: Dim = d(-1, 1, -1, 0, 0, 0, 0, 0);
const KVISC: Dim = d(2, 0, -1, 0, 0, 0, 0, 0);
const CHARGE: Dim = d(0, 0, 1, 0, 1, 0, 0, 0);
const VOLT: Dim = d(2, 1, -3, 0, -1, 0, 0, 0);
const OHM: Dim = d(2, 1, -3, 0, -2, 0, 0, 0);
const SIEMENS: Dim = d(-2, -1, 3, 0, 2, 0, 0, 0);
const FARAD: Dim = d(-2, -1, 4, 0, 2, 0, 0, 0);
const HENRY: Dim = d(2, 1, -2, 0, -2, 0, 0, 0);
const WEBER: Dim = d(2, 1, -2, 0, -1, 0, 0, 0);
const TESLA: Dim = d(0, 1, -2, 0, -1, 0, 0, 0);
const DENS: Dim = d(-3, 1, 0, 0, 0, 0, 0, 0);

const PI: f64 = std::f64::consts::PI;
const IN: f64 = 0.0254;
const FT: f64 = 0.3048;
const LB: f64 = 0.453_592_37;
const GN: f64 = 9.806_65;
const LBF: f64 = LB * GN;
const GAL: f64 = 231.0 * IN * IN * IN;
const BTU: f64 = 1_055.055_852_62;
const HP: f64 = 550.0 * FT * LBF;

macro_rules! units {
    ($($sym:expr, $f:expr, $dim:expr, $name:expr, $group:expr;)*) => { &[$(Unit { sym: $sym, factor: $f, dim: $dim, offset: 0.0, name: $name, group: $group }),*] };
}

/// The unit table (factors from NIST SP 811, 2008, Appendix B). Symbols are matched exactly;
/// aliases come after the main symbol and share its factor.
pub static UNITS: &[Unit] = units![
    // Length
    "m", 1.0, L, "metre", "Length"; "km", 1e3, L, "kilometre", "Length"; "cm", 1e-2, L, "centimetre", "Length"; "mm", 1e-3, L, "millimetre", "Length";
    "µm", 1e-6, L, "micrometre", "Length"; "um", 1e-6, L, "micrometre", "Length"; "nm", 1e-9, L, "nanometre", "Length";
    "in", IN, L, "inch", "Length"; "ft", FT, L, "foot", "Length"; "yd", 0.9144, L, "yard", "Length"; "mi", 1609.344, L, "mile", "Length";
    "dm", 0.1, L, "decimetre", "Length";
    "nmi", 1852.0, L, "nautical mile", "Length"; "mil", 2.54e-5, L, "mil (thou)", "Length";
    // Mass
    "kg", 1.0, M, "kilogram", "Mass"; "g", 1e-3, M, "gram", "Mass"; "mg", 1e-6, M, "milligram", "Mass"; "t", 1e3, M, "tonne", "Mass"; "tonne", 1e3, M, "tonne", "Mass";
    "lb", LB, M, "pound (mass)", "Mass"; "lbm", LB, M, "pound (mass)", "Mass"; "oz", LB / 16.0, M, "ounce", "Mass"; "slug", LBF / FT, M, "slug", "Mass";
    "ton_us", 2000.0 * LB, M, "short ton", "Mass"; "grain", LB / 7000.0, M, "grain", "Mass";
    "Mg", 1e3, M, "megagram", "Mass"; "µg", 1e-9, M, "microgram", "Mass";
    // Time
    "s", 1.0, T, "second", "Time"; "ms", 1e-3, T, "millisecond", "Time"; "µs", 1e-6, T, "microsecond", "Time"; "us", 1e-6, T, "microsecond", "Time";
    "min", 60.0, T, "minute", "Time"; "h", 3600.0, T, "hour", "Time"; "hr", 3600.0, T, "hour", "Time"; "day", 86400.0, T, "day", "Time";
    "week", 604_800.0, T, "week", "Time"; "yr", 31_557_600.0, T, "year (365.25 days)", "Time";
    "ns", 1e-9, T, "nanosecond", "Time";
    // Temperature (absolute scales have an offset; K and °R are the same as their differences)
    "K", 1.0, TEMP, "kelvin", "Temperature"; "°R", 5.0 / 9.0, TEMP, "degree Rankine", "Temperature"; "degR", 5.0 / 9.0, TEMP, "degree Rankine", "Temperature";
    "Δ°C", 1.0, TEMP, "degree Celsius (difference)", "Temperature"; "delta°C", 1.0, TEMP, "degree Celsius (difference)", "Temperature"; "deltaC", 1.0, TEMP, "degree Celsius (difference)", "Temperature";
    "Δ°F", 5.0 / 9.0, TEMP, "degree Fahrenheit (difference)", "Temperature"; "delta°F", 5.0 / 9.0, TEMP, "degree Fahrenheit (difference)", "Temperature"; "deltaF", 5.0 / 9.0, TEMP, "degree Fahrenheit (difference)", "Temperature";
    // Current, amount, light
    "A", 1.0, I, "ampere", "Electric"; "mA", 1e-3, I, "milliampere", "Electric"; "kA", 1e3, I, "kiloampere", "Electric";
    "mol", 1.0, N_, "mole", "Amount"; "kmol", 1e3, N_, "kilomole", "Amount"; "mmol", 1e-3, N_, "millimole", "Amount"; "lbmol", LB * 1e3, N_, "pound-mole", "Amount";
    // Standard volumes of gas (0.3.1) count the gas, as moles of ideal gas at their reference: a normal m³ at 0 °C
    // and 101.325 kPa, a standard m³ at 15 °C and 101.325 kPa, a standard cubic foot at 60 °F and 14.696 psia.
    "Nm3", NM3, N_, "normal cubic metre of gas (0 °C, 101.325 kPa)", "Amount"; "Sm3", SM3, N_, "standard cubic metre of gas (15 °C, 101.325 kPa)", "Amount";
    "scf", SCF, N_, "standard cubic foot of gas (60 °F, 14.696 psia)", "Amount"; "MMscf", 1e6 * SCF, N_, "million standard cubic feet of gas", "Amount";
    "MMSCFD", 1e6 * SCF / 86_400.0, d(0, 0, -1, 0, 0, 1, 0, 0), "million standard cubic feet of gas per day", "Amount flow";
    "SCFM", SCF / 60.0, d(0, 0, -1, 0, 0, 1, 0, 0), "standard cubic feet of gas per minute", "Amount flow";
    "cd", 1.0, J_, "candela", "Light";
    // Angle
    "rad", 1.0, ANGLE, "radian", "Angle"; "deg", PI / 180.0, ANGLE, "degree", "Angle"; "°", PI / 180.0, ANGLE, "degree", "Angle";
    "rev", 2.0 * PI, ANGLE, "revolution", "Angle"; "arcmin", PI / 10800.0, ANGLE, "arc minute", "Angle"; "arcsec", PI / 648_000.0, ANGLE, "arc second", "Angle";
    "gon", PI / 200.0, ANGLE, "gon (grad)", "Angle";
    // Area
    "ha", 1e4, AREA, "hectare", "Area"; "acre", 4_046.856_422_4, AREA, "acre (international)", "Area";
    // Volume
    "L", 1e-3, VOL, "litre", "Volume"; "l", 1e-3, VOL, "litre", "Volume"; "mL", 1e-6, VOL, "millilitre", "Volume"; "ml", 1e-6, VOL, "millilitre", "Volume";
    "gal", GAL, VOL, "US gallon", "Volume"; "gal_uk", 4.546_09e-3, VOL, "imperial gallon", "Volume"; "bbl", 42.0 * GAL, VOL, "barrel (oil)", "Volume";
    "cc", 1e-6, VOL, "cubic centimetre", "Volume"; "qt", GAL / 4.0, VOL, "US liquid quart", "Volume"; "pt", GAL / 8.0, VOL, "US liquid pint", "Volume"; "fl_oz", GAL / 128.0, VOL, "US fluid ounce", "Volume";
    // Force
    "N", 1.0, FORCE, "newton", "Force"; "mN", 1e-3, FORCE, "millinewton", "Force"; "kN", 1e3, FORCE, "kilonewton", "Force"; "MN", 1e6, FORCE, "meganewton", "Force";
    "kgf", GN, FORCE, "kilogram-force", "Force"; "lbf", LBF, FORCE, "pound-force", "Force"; "kip", 1000.0 * LBF, FORCE, "kip", "Force"; "dyn", 1e-5, FORCE, "dyne", "Force";
    "tf", 1000.0 * GN, FORCE, "tonne-force", "Force"; "ozf", LBF / 16.0, FORCE, "ounce-force", "Force";
    // Pressure and stress
    "Pa", 1.0, PRESS, "pascal", "Pressure"; "kPa", 1e3, PRESS, "kilopascal", "Pressure"; "MPa", 1e6, PRESS, "megapascal", "Pressure"; "GPa", 1e9, PRESS, "gigapascal", "Pressure";
    "hPa", 1e2, PRESS, "hectopascal", "Pressure"; "bar", 1e5, PRESS, "bar", "Pressure"; "mbar", 1e2, PRESS, "millibar", "Pressure"; "atm", 101_325.0, PRESS, "standard atmosphere", "Pressure";
    "psi", LBF / (IN * IN), PRESS, "pound-force per square inch", "Pressure"; "ksi", 1000.0 * LBF / (IN * IN), PRESS, "kip per square inch", "Pressure";
    "psf", LBF / (FT * FT), PRESS, "pound-force per square foot", "Pressure"; "torr", 101_325.0 / 760.0, PRESS, "torr", "Pressure";
    "mmHg", 133.322_387_415, PRESS, "millimetre of mercury (conventional)", "Pressure"; "inHg", 3386.389, PRESS, "inch of mercury (conventional)", "Pressure";
    "mH2O", GN * 1000.0, PRESS, "metre of water (conventional)", "Pressure"; "inH2O", GN * 1000.0 * IN, PRESS, "inch of water (conventional)", "Pressure";
    "at", GN * 1e4, PRESS, "technical atmosphere (kgf/cm²)", "Pressure"; "psia", LBF / (IN * IN), PRESS, "pound-force per square inch (absolute)", "Pressure";
    // Gauge pressures (0.3.1): over the local atmosphere, marked on the value (see GAUGE); to_abs adds the atmosphere.
    "barg", 1e5, PRESS, "bar gauge (over the atmosphere)", "Pressure"; "kPag", 1e3, PRESS, "kilopascal gauge (over the atmosphere)", "Pressure";
    "MPag", 1e6, PRESS, "megapascal gauge (over the atmosphere)", "Pressure"; "psig", LBF / (IN * IN), PRESS, "pound-force per square inch gauge (over the atmosphere)", "Pressure";
    // Energy, work, torque
    "J", 1.0, ENERGY, "joule", "Energy"; "kJ", 1e3, ENERGY, "kilojoule", "Energy"; "MJ", 1e6, ENERGY, "megajoule", "Energy"; "GJ", 1e9, ENERGY, "gigajoule", "Energy";
    "Wh", 3600.0, ENERGY, "watt hour", "Energy"; "kWh", 3.6e6, ENERGY, "kilowatt hour", "Energy"; "MWh", 3.6e9, ENERGY, "megawatt hour", "Energy";
    "cal", 4.184, ENERGY, "calorie (thermochemical)", "Energy"; "kcal", 4184.0, ENERGY, "kilocalorie (thermochemical)", "Energy";
    "BTU", BTU, ENERGY, "British thermal unit (IT)", "Energy"; "Btu", BTU, ENERGY, "British thermal unit (IT)", "Energy"; "therm", 1e5 * BTU, ENERGY, "therm", "Energy";
    "eV", 1.602_176_634e-19, ENERGY, "electronvolt", "Energy"; "erg", 1e-7, ENERGY, "erg", "Energy";
    "MMBTU", 1e6 * BTU, ENERGY, "million BTU", "Energy"; "TJ", 1e12, ENERGY, "terajoule", "Energy";
    // Power
    "W", 1.0, POWER, "watt", "Power"; "mW", 1e-3, POWER, "milliwatt", "Power"; "kW", 1e3, POWER, "kilowatt", "Power"; "MW", 1e6, POWER, "megawatt", "Power"; "GW", 1e9, POWER, "gigawatt", "Power";
    "hp", HP, POWER, "horsepower (mechanical)", "Power"; "hp_metric", 735.498_75, POWER, "horsepower (metric)", "Power"; "PS", 735.498_75, POWER, "horsepower (metric)", "Power";
    "TR", 12_000.0 * BTU / 3600.0, POWER, "ton of refrigeration", "Power"; "VA", 1.0, POWER, "volt-ampere", "Power"; "kVA", 1e3, POWER, "kilovolt-ampere", "Power"; "MVA", 1e6, POWER, "megavolt-ampere", "Power";
    "var", 1.0, POWER, "volt-ampere reactive", "Power"; "kvar", 1e3, POWER, "kilovolt-ampere reactive", "Power";
    // Frequency and rotation
    "Hz", 1.0, FREQ, "hertz", "Frequency"; "kHz", 1e3, FREQ, "kilohertz", "Frequency"; "MHz", 1e6, FREQ, "megahertz", "Frequency";
    "rpm", 2.0 * PI / 60.0, ANGVEL, "revolution per minute", "Rotation"; "rps", 2.0 * PI, ANGVEL, "revolution per second", "Rotation";
    "GHz", 1e9, FREQ, "gigahertz", "Frequency";
    // Acceleration: standard gravity as a unit, so an acceleration can be given and shown as so many g (3 gn).
    "gn", GN, d(1, 0, -2, 0, 0, 0, 0, 0), "standard gravity", "Acceleration";
    // Speed
    "mph", 1609.344 / 3600.0, SPEED, "mile per hour", "Speed"; "kn", 1852.0 / 3600.0, SPEED, "knot", "Speed"; "knot", 1852.0 / 3600.0, SPEED, "knot", "Speed";
    "kph", 1000.0 / 3600.0, SPEED, "kilometre per hour", "Speed"; "fpm", FT / 60.0, SPEED, "foot per minute", "Speed"; "fps", FT, SPEED, "foot per second", "Speed";
    // Flow
    "gpm", GAL / 60.0, FLOW, "US gallon per minute", "Flow"; "cfm", FT * FT * FT / 60.0, FLOW, "cubic foot per minute", "Flow"; "lpm", 1e-3 / 60.0, FLOW, "litre per minute", "Flow";
    "bpd", 42.0 * GAL / 86400.0, FLOW, "barrel per day", "Flow"; "MGD", 1e6 * GAL / 86400.0, FLOW, "million US gallons per day", "Flow";
    "tph", 1000.0 / 3600.0, MFLOW, "tonne per hour", "Mass flow";
    "gph", GAL / 3600.0, FLOW, "US gallon per hour", "Flow";
    // Viscosity
    "P", 0.1, DVISC, "poise", "Viscosity"; "cP", 1e-3, DVISC, "centipoise", "Viscosity"; "St", 1e-4, KVISC, "stokes", "Viscosity"; "cSt", 1e-6, KVISC, "centistokes", "Viscosity";
    // Electric
    "V", 1.0, VOLT, "volt", "Electric"; "mV", 1e-3, VOLT, "millivolt", "Electric"; "kV", 1e3, VOLT, "kilovolt", "Electric";
    "Ω", 1.0, OHM, "ohm", "Electric"; "ohm", 1.0, OHM, "ohm", "Electric"; "kΩ", 1e3, OHM, "kilohm", "Electric"; "kohm", 1e3, OHM, "kilohm", "Electric"; "MΩ", 1e6, OHM, "megohm", "Electric"; "mΩ", 1e-3, OHM, "milliohm", "Electric"; "µΩ", 1e-6, OHM, "microohm", "Electric"; "nΩ", 1e-9, OHM, "nanoohm", "Electric";
    "S", 1.0, SIEMENS, "siemens", "Electric"; "C", 1.0, CHARGE, "coulomb", "Electric"; "Ah", 3600.0, CHARGE, "ampere hour", "Electric"; "mAh", 3.6, CHARGE, "milliampere hour", "Electric";
    "F", 1.0, FARAD, "farad", "Electric"; "µF", 1e-6, FARAD, "microfarad", "Electric"; "uF", 1e-6, FARAD, "microfarad", "Electric"; "nF", 1e-9, FARAD, "nanofarad", "Electric"; "pF", 1e-12, FARAD, "picofarad", "Electric";
    "H", 1.0, HENRY, "henry", "Electric"; "mH", 1e-3, HENRY, "millihenry", "Electric"; "Wb", 1.0, WEBER, "weber", "Electric"; "T", 1.0, TESLA, "tesla", "Electric"; "mT", 1e-3, TESLA, "millitesla", "Electric";
    "µA", 1e-6, I, "microampere", "Electric"; "uA", 1e-6, I, "microampere", "Electric"; "GΩ", 1e9, OHM, "gigohm", "Electric"; "µH", 1e-6, HENRY, "microhenry", "Electric";
    "G", 1e-4, TESLA, "gauss", "Electric"; "µT", 1e-6, TESLA, "microtesla", "Electric";
    "lm", 1.0, J_, "lumen", "Light"; "lx", 1.0, d(-2, 0, 0, 0, 0, 0, 1, 0), "lux", "Light";
    // Density
    "sg", 1000.0, DENS, "specific gravity (× water at 1000 kg/m³)", "Density";
    "pcf", LB / (FT * FT * FT), DENS, "pound per cubic foot", "Density";
    // Dimensionless
    "%", 0.01, NONE, "percent", "Ratio"; "ppm", 1e-6, NONE, "parts per million", "Ratio"; "ppb", 1e-9, NONE, "parts per billion", "Ratio";
];

/// Absolute temperature scales: K = factor × value + offset.
pub static ABS_TEMPS: &[Unit] = &[
    Unit { sym: "°C", factor: 1.0, dim: TEMP, offset: 273.15, name: "degree Celsius", group: "Temperature" },
    Unit { sym: "degC", factor: 1.0, dim: TEMP, offset: 273.15, name: "degree Celsius", group: "Temperature" },
    Unit { sym: "°F", factor: 5.0 / 9.0, dim: TEMP, offset: 459.67 * 5.0 / 9.0, name: "degree Fahrenheit", group: "Temperature" },
    Unit { sym: "degF", factor: 5.0 / 9.0, dim: TEMP, offset: 459.67 * 5.0 / 9.0, name: "degree Fahrenheit", group: "Temperature" },
];

/// Moles of ideal gas in a normal m³, a standard m³ and a standard cubic foot (p V / (R T) at each reference).
const R_GAS: f64 = 8.314_462_618;
const NM3: f64 = 101_325.0 / (R_GAS * 273.15);
const SM3: f64 = 101_325.0 / (R_GAS * 288.15);
const SCF: f64 = 14.696 * LBF / (IN * IN) * FT * FT * FT / (R_GAS * (60.0 + 459.67) * 5.0 / 9.0);

/// Gauge pressure units: a value in one is over the atmosphere, marked on the value (0.3.1).
pub const GAUGE: [&str; 4] = ["barg", "kPag", "MPag", "psig"];
/// Whether a unit's text is a gauge pressure unit (one on its own: barg, not barg/m).
pub fn is_gauge(text: &str) -> bool { let t = text.trim(); GAUGE.contains(&t) && !CUSTOM.with(|c| c.borrow().iter().any(|u| u.0 == t)) }
/// The plain unit of a gauge unit (barg: bar), else the unit itself.
pub fn ungauged(u: &str) -> &str { if GAUGE.contains(&u) { &u[..u.len() - 1] } else { u } }
/// Standard gas volumes built in from 0.3.1: a sheet that defined one itself (unit MMSCFD = …) keeps its own.
pub const STANDARD: [&str; 6] = ["Nm3", "Sm3", "scf", "MMscf", "MMSCFD", "SCFM"];

pub fn lookup(sym: &str) -> Option<&'static Unit> {
    UNITS.iter().chain(ABS_TEMPS).find(|u| u.sym == sym)
}

/// A hint for a word after a number that is not a unit: the unit it likely means (kw → kW, metres → m), or how to
/// write a gauge pressure.
pub fn suggest(w: &str) -> Option<String> {
    let l = w.to_lowercase();
    if w == "Nm" { return Some("for a torque write N*m; a normal cubic metre of gas is Nm3, as in 1200 Nm3/h.".into()); }
    if w == "Sm" { return Some("a standard cubic metre of gas is Sm3, as in 1200 Sm3/h.".into()); }
    let all = || UNITS.iter().chain(ABS_TEMPS);
    if let Some(u) = all().find(|u| u.sym.to_lowercase() == l) { return Some(format!("did you mean {}?", u.sym)); }
    // A spelled-out name, in either spelling, singular or plural: metres, meters, Kelvin, pounds.
    let n = l.replace("meter", "metre").replace("liter", "litre");
    let n = n.strip_suffix("es").filter(|n| n.ends_with("inch")).or_else(|| n.strip_suffix('s')).unwrap_or(&n).to_string();
    let n = if n == "feet" { "foot".into() } else { n };
    all().find(|u| u.name.to_lowercase() == n).map(|u| format!("did you mean {}?", u.sym))
}

// The sheet's own units (0.2.9), defined by `unit bbl = 158.987 L` lines and known to the lines below while the
// sheet is worked out. Each run has its own thread, so one sheet's units never reach another's.
thread_local! { static CUSTOM: std::cell::RefCell<Vec<(String, f64, Dim)>> = const { std::cell::RefCell::new(Vec::new()) }; }

thread_local! { static PREFER: std::cell::RefCell<Vec<UnitExpr>> = const { std::cell::RefCell::new(Vec::new()) }; }

/// Other spellings of units that have a main symbol (um for µm, degC for °C): left out of unit menus and lists of choices.
pub const ALIASES: [&str; 19] = ["um", "us", "uF", "l", "ml", "lbm", "Btu", "degR", "degC", "degF", "deltaC", "deltaF", "delta°C", "delta°F", "tonne", "hr", "knot", "ohm", "kohm"];

/// The sheet's preferred units (0.2.32), for the calculation on this thread.
pub fn prefer_set(list: &[String]) { PREFER.with(|p| *p.borrow_mut() = list.iter().filter_map(|u| parse(u).ok()).collect()); }

/// Preferred units checked: each a known unit (not a plain number), at most one per kind of quantity (a later one
/// replaces an earlier one of the same kind), at most 40.
pub fn prefer_check(list: &[String]) -> Result<Vec<String>, String> {
    let mut out: Vec<(String, UnitExpr)> = vec![];
    for u in list.iter().map(|u| u.trim()).filter(|u| !u.is_empty()) {
        // A temperature difference unit is the scale: °C shows a difference as Δ°C and an absolute temperature as °C.
        // A gauge unit is the scale too: barg shows a gauge pressure in barg and any other pressure in bar.
        let u = match u { "Δ°C" | "delta°C" | "deltaC" | "degC" => "°C", "Δ°F" | "delta°F" | "deltaF" | "degF" => "°F", "degR" => "°R", _ => ungauged(u) };
        let e = parse(u).map_err(|_| format!("“{u}” is not a unit."))?;
        if is_none(&e.dim) { return Err(format!("“{u}” has no dimension: choose a unit of a quantity, such as bar or kW.")); }
        out.retain(|x| !(same(&x.1.dim, &e.dim) && x.1.dim[7] == e.dim[7]));
        out.push((u.to_string(), e));
    }
    if out.len() > 40 { return Err("At most 40 preferred units.".into()); }
    Ok(out.into_iter().map(|x| x.0).collect())
}

/// The preferred unit for a dimension, when the sheet has one.
fn preferred(dim: &Dim) -> Option<String> { PREFER.with(|p| p.borrow().iter().find(|u| same(&u.dim, dim) && u.dim[7] == dim[7]).map(|u| u.text.clone())) }

/// Forgets the sheet's own units (the start of a run).
pub fn custom_clear() { CUSTOM.with(|c| c.borrow_mut().clear()); }

/// Adds a unit of the sheet's own: its symbol, its factor to SI and its dimension.
pub fn custom_add(sym: &str, factor: f64, dim: Dim) { CUSTOM.with(|c| c.borrow_mut().push((sym.to_string(), factor, dim))); }

/// The sheet's own units, to hand on to work done elsewhere with the same sheet (its .docx export).
pub fn custom_list() -> Vec<(String, f64, Dim)> { CUSTOM.with(|c| c.borrow().clone()) }

/// The sheet's own units with this dimension (for a result's unit menu).
pub fn custom_like(dim: &Dim) -> Vec<String> { CUSTOM.with(|c| c.borrow().iter().filter(|u| same(&u.2, dim)).map(|u| u.0.clone()).collect()) }

/// A unit by its symbol, built in or the sheet's own: (factor to SI, dimension, offset for °C and °F).
pub fn find(sym: &str) -> Option<(f64, Dim, f64)> {
    if STANDARD.contains(&sym) || GAUGE.contains(&sym) { if let Some(c) = CUSTOM.with(|c| c.borrow().iter().find(|u| u.0 == sym).map(|u| (u.1, u.2, 0.0))) { return Some(c); } }
    lookup(sym).map(|u| (u.factor, u.dim, u.offset)).or_else(|| CUSTOM.with(|c| c.borrow().iter().find(|u| u.0 == sym).map(|u| (u.1, u.2, 0.0))))
}

/// A parsed unit expression: its factor to SI, its dimension, and an absolute temperature offset
/// (only for a lone °C or °F).
#[derive(Debug, Clone, PartialEq)]
pub struct UnitExpr { pub factor: f64, pub dim: Dim, pub offset: f64, pub text: String }

/// Parses a unit expression on its own, such as `kN*m`, `m^3/h`, `W/(m^2*K)`, `m/s²` or `N·m`.
pub fn parse(s: &str) -> Result<UnitExpr, String> {
    let toks = crate::parse::lex(s).map_err(|e| e.msg)?;
    // 1/s, 1/(m·K): a reciprocal, as labels are written.
    let inv = matches!(toks.first(), Some((crate::parse::Tok::Num(n), _)) if *n == 1.0) && matches!(toks.get(1), Some((crate::parse::Tok::Op("/"), _)));
    let mut p = crate::parse::UnitParser { toks: &toks, i: if inv { 2 } else { 0 }, known: &[] };
    let u = p.expr().ok_or_else(|| format!("“{s}” is not a unit."))?;
    if p.i < toks.len() { return Err(format!("“{s}” is not a unit.")); }
    if inv { if u.offset != 0.0 { return Err(format!("“{s}” is not a unit.")); } return Ok(UnitExpr { factor: 1.0 / u.factor, dim: div(&NONE, &u.dim), offset: 0.0, text: format!("1/{}", u.text) }); }
    Ok(u)
}

/// Preferred units to show a dimension in, smallest first; the largest whose value is ≥ 1 is used.
/// Whether a dimension has named units to show it in for a unit system.
pub fn has_ladder(dim: &Dim, us: bool) -> bool { ladder(dim, us).is_some() }

fn ladder(dim: &Dim, us: bool) -> Option<&'static [&'static str]> {
    let k = |x: Dim| same(dim, &x);
    Some(match () {
        _ if k(L) => if us { &["in", "ft", "mi"] } else { &["mm", "m", "km"] },
        _ if k(M) => if us { &["lb"] } else { &["g", "kg", "t"] },
        _ if k(T) => &["ms", "s", "min", "h"],
        _ if k(AREA) => if us { &["in^2", "ft^2"] } else { &["mm^2", "m^2"] },
        _ if k(VOL) => if us { &["in^3", "ft^3"] } else { &["mm^3", "L", "m^3"] },
        _ if k(FORCE) => if us { &["lbf", "kip"] } else { &["N", "kN", "MN"] },
        _ if k(PRESS) => if us { &["psi", "ksi"] } else { &["Pa", "kPa", "MPa", "GPa"] },
        _ if k(ENERGY) && dim[7] >= 0 => if us { &["BTU"] } else { &["J", "kJ", "MJ", "GJ"] },
        // A torque: a power over a speed (J/rad), or a force times a length.
        _ if k(ENERGY) => if us { &["lbf*in", "lbf*ft", "kip*ft"] } else { &["N*mm", "N*m", "kN*m", "MN*m"] },
        _ if k(POWER) => if us { &["hp"] } else { &["W", "kW", "MW", "GW"] },
        _ if k(FREQ) && dim[7] != 0 => &["rad/s"],
        _ if k(FREQ) => &["Hz", "kHz", "MHz"],
        _ if k(SPEED) => if us { &["ft/s"] } else { &["m/s"] },
        _ if k(FLOW) => if us { &["gpm"] } else { &["m^3/h"] },
        _ if k(MFLOW) => if us { &["lb/h"] } else { &["kg/s"] },
        _ if k(DENS) => if us { &["lb/ft^3"] } else { &["kg/m^3"] },
        _ if k(DVISC) => &["Pa*s"],
        _ if k(KVISC) => &["m^2/s"],
        _ if k(I) => &["mA", "A", "kA"],
        _ if k(VOLT) => &["mV", "V", "kV"],
        _ if k(OHM) => &["mΩ", "Ω", "kΩ", "MΩ"],
        _ if k(CHARGE) => &["C"],
        _ if k(FARAD) => &["pF", "nF", "µF", "F"],
        _ if k(HENRY) => &["mH", "H"],
        _ if k(TEMP) => if us { &["Δ°F"] } else { &["K"] },
        _ if k(N_) => &["mol", "kmol"],
        _ if k(d(1, 0, -2, 0, 0, 0, 0, 0)) => if us { &["ft/s^2"] } else { &["m/s^2"] },
        _ if k(d(0, 1, 0, 0, 0, 0, 0, 0)) => &["kg"],
        _ if k(d(-1, 1, -2, 0, 0, 0, 0, 0)) => &["Pa"],
        _ if k(d(1, 1, -3, -1, 0, 0, 0, 0)) => if us { &["BTU/(h*ft*°R)"] } else { &["W/(m*K)"] },
        _ if k(d(0, 1, -3, -1, 0, 0, 0, 0)) => if us { &["BTU/(h*ft^2*°R)"] } else { &["W/(m^2*K)"] },
        _ if k(d(2, 0, -2, -1, 0, 0, 0, 0)) => if us { &["BTU/(lb*°R)"] } else { &["J/(kg*K)", "kJ/(kg*K)"] },
        _ if k(d(2, 1, -2, -1, 0, -1, 0, 0)) => &["J/(mol*K)"],
        _ if k(d(2, 0, -2, 0, 0, 0, 0, 0)) => if us { &["BTU/lb"] } else { &["J/kg", "kJ/kg"] },
        _ if k(d(4, 0, 0, 0, 0, 0, 0, 0)) => if us { &["in^4"] } else { &["mm^4", "m^4"] },
        _ if k(d(-1, 0, 0, 0, 0, 0, 0, 0)) => &["1/m"],
        _ if k(d(0, 1, -2, 0, 0, 0, 0, 0)) => if us { &["lbf/ft"] } else { &["N/m", "kN/m"] },
        _ if k(d(1, 1, -2, 0, 0, 0, 0, 0)) => &["N"],
        // Kinds that have a usual unit of their own: heat flux, mass flux, moment of inertia.
        _ if k(d(0, 1, -3, 0, 0, 0, 0, 0)) => if us { &["BTU/(h*ft^2)"] } else { &["W/m^2", "kW/m^2"] },
        _ if k(d(-2, 1, -1, 0, 0, 0, 0, 0)) => if us { &["lb/(h*ft^2)"] } else { &["kg/(m^2*s)"] },
        _ if k(d(2, 1, 0, 0, 0, 0, 0, 0)) => if us { &["lb*ft^2"] } else { &["kg*m^2"] },
        _ => return None,
    })
}

/// The unit to show a value in: the user's choice if it fits, else the ladder for the unit system,
/// else named SI units (W/m, K·m/W, J·s), else SI base units. Returns (factor, offset, label).
pub fn display(si: f64, dim: &Dim, abs: bool, want: &str, us: bool) -> (f64, f64, String) {
    // A pressure marked absolute is a gauge pressure (0.3.1): in barg, kPag, MPag or psig, never in a plain unit; a
    // plain pressure is never shown in a gauge unit.
    if same(dim, &PRESS) {
        // The sheet's preferred pressure unit stands for both kinds: barg shows a plain pressure in bar.
        let pw = if want.trim().is_empty() { preferred(dim).unwrap_or_default() } else { want.trim().to_string() };
        let w = pw.as_str();
        if abs {
            if is_gauge(w) { if let Ok(u) = parse(w) { return (u.factor, 0.0, u.text); } }
            let (_, _, l) = display(si, dim, false, w, us);
            let g = format!("{l}g");
            return match parse(&g) { Ok(u) if is_gauge(&g) => (u.factor, 0.0, g), _ => if us { (LBF / (IN * IN), 0.0, "psig".into()) } else if si.abs() >= 1e5 { (1e5, 0.0, "barg".into()) } else { (1e3, 0.0, "kPag".into()) } };
        }
        if is_gauge(w) { return display(si, dim, false, ungauged(w), us); }
        if !w.is_empty() && want.trim().is_empty() { return display(si, dim, false, w, us); }
    }
    // Standard gravity is shown as g (0.2.32): an acceleration "in g" is in gn (g alone is the gram).
    let want = if want.trim() == "g" && same(dim, &d(1, 0, -2, 0, 0, 0, 0, 0)) { "gn" } else { want };
    // A result with no unit of its own takes the sheet's preferred unit for its kind, in either unit system.
    let pref = if want.trim().is_empty() { preferred(dim) } else { None };
    let want = pref.as_deref().unwrap_or(want);
    if !want.trim().is_empty() {
        if let Ok(u) = parse(want) {
            if same(&u.dim, dim) {
                // A frequency counts cycles (Hz) and an angular speed radians (rad/s, rpm): 50 Hz is 3000 rpm
                // and 314.2 rad/s is 50 Hz, one cycle being 2π rad.
                if same(dim, &FREQ) && u.dim[7] != dim[7] { return (u.factor * (2.0 * PI).powi((dim[7] - u.dim[7]) as i32), 0.0, pretty(&u.text)); }
                // An absolute temperature shown in °C/°F uses the offset; a difference uses Δ.
                if u.offset != 0.0 && !abs { return (u.factor, 0.0, if u.factor == 1.0 { "Δ°C" } else { "Δ°F" }.into()); }
                return (u.factor, if abs { u.offset } else { 0.0 }, pretty(&u.text));
            }
        }
    }
    if abs && same(dim, &TEMP) {
        return if us { (5.0 / 9.0, 459.67 * 5.0 / 9.0, "°F".into()) } else { (1.0, 273.15, "°C".into()) };
    }
    if is_none(dim) {
        return if dim[7] != 0 && want.is_empty() { (PI / 180.0, 0.0, "°".into()) } else { (1.0, 0.0, String::new()) };
    }
    if let Some(l) = ladder(dim, us) {
        let mut pick = l[0];
        // A value that rounds to 1 of a unit takes that unit: 0.99999 m is 1 m, not 1000 mm.
        for s in l { if let Ok(u) = parse(s) { if si.abs() / u.factor >= 0.99995 { pick = s; } } }
        if let Ok(u) = parse(pick) { return (u.factor, 0.0, pretty(pick)); }
    }
    (1.0, 0.0, label(dim))
}

/// A dimension in named SI units where a short form exists (W/m, K·m/W, J·s, kg/(m²·s)), else base units.
pub fn label(dim: &Dim) -> String { named(dim).unwrap_or_else(|| base_label(dim)) }

/// The shortest product of one named unit (W, J, N, Pa, …) and up to three base units with this dimension;
/// with as few parts, small powers win (J·s, not W·s²), then base units alone, then the earlier named unit (W/m
/// before N/s). Kinds with a usual unit of their own (W/m², kg·m²) are in the ladder above.
fn named(dim: &Dim) -> Option<String> {
    const DERIVED: [(&str, Dim); 12] = [("W", POWER), ("J", ENERGY), ("N", FORCE), ("Pa", PRESS), ("V", VOLT), ("Ω", OHM), ("C", CHARGE), ("F", FARAD), ("H", HENRY), ("S", SIEMENS), ("Wb", WEBER), ("T", TESLA)];
    const BASE: [(&str, usize); 6] = [("kg", 1), ("m", 0), ("s", 2), ("K", 3), ("A", 4), ("mol", 5)];
    let target: [i8; 7] = std::array::from_fn(|i| dim[i]);
    if target == [0; 7] { return None; }
    // (parts, sum of all powers, a named unit at all, its rank, its power) → label: J·s before W·s² and kg·m²/s.
    type Key = (usize, u8, bool, usize, i8);
    let mut best: Option<(Key, String)> = None;
    for (rank, (sym, dd)) in std::iter::once(("", NONE)).chain(DERIVED).enumerate() {
        for p in if sym.is_empty() { vec![0i8] } else { vec![1, -1, 2, -2] } {
            let rest: [i8; 7] = std::array::from_fn(|i| (target[i] as i16 - dd[i] as i16 * p as i16).clamp(-100, 100) as i8);
            let base: Vec<(usize, i8)> = BASE.iter().map(|b| (b.1, rest[b.1])).filter(|x| x.1 != 0).collect();
            if rest[6] != 0 || base.len() > 3 || base.iter().any(|x| x.1.abs() > 4) { continue; }
            let parts = base.len() + usize::from(p != 0);
            if parts > 3 || parts == 0 { continue; }
            let key = (parts, base.iter().map(|x| x.1.unsigned_abs()).sum::<u8>() + p.unsigned_abs(), p != 0, rank, -p);
            if best.as_ref().is_some_and(|b| b.0 <= key) { continue; }
            let mut num: Vec<String> = vec![];
            let mut den: Vec<String> = vec![];
            let mut put = |s: &str, e: i8| { let t = if e.abs() == 1 { s.to_string() } else { format!("{s}{}", sup(e.unsigned_abs() as i32)) }; if e > 0 { num.push(t) } else { den.push(t) } };
            if p != 0 { put(sym, p); }
            for (i, e) in &base { put(BASE.iter().find(|b| b.1 == *i).map(|b| b.0).unwrap_or("?"), *e); }
            let text = match (num.is_empty(), den.len()) {
                (true, 1) => format!("1/{}", den[0]),
                (true, _) => format!("1/({})", den.join("·")),
                (false, 0) => num.join("·"),
                (false, 1) => format!("{}/{}", num.join("·"), den[0]),
                (false, _) => format!("{}/({})", num.join("·"), den.join("·")),
            };
            best = Some((key, text));
        }
    }
    best.map(|b| b.1)
}

/// SI base units for a dimension with no named unit, such as kg·m²/s³.
pub fn base_label(dim: &Dim) -> String {
    const SYM: [&str; 8] = ["m", "kg", "s", "K", "A", "mol", "cd", "rad"];
    let part = |pos: bool| -> Vec<String> {
        (0..7).filter(|&i| if pos { dim[i] > 0 } else { dim[i] < 0 }).map(|i| { let e = dim[i].unsigned_abs(); if e == 1 { SYM[i].to_string() } else { format!("{}{}", SYM[i], sup(e as i32)) } }).collect()
    };
    let (n, dn) = (part(true), part(false));
    match (n.is_empty(), dn.len()) {
        (true, 0) => String::new(),
        (true, _) => format!("1/{}", dn.join("·")),
        (false, 0) => n.join("·"),
        (false, 1) => format!("{}/{}", n.join("·"), dn[0]),
        (false, _) => format!("{}/({})", n.join("·"), dn.join("·")),
    }
}

fn sup(n: i32) -> String {
    n.to_string().chars().map(|c| match c { '-' => '⁻', '0' => '⁰', '1' => '¹', '2' => '²', '3' => '³', '4' => '⁴', '5' => '⁵', '6' => '⁶', '7' => '⁷', '8' => '⁸', _ => '⁹' }).collect()
}

/// `m^3/h` → `m³/h`, `kN*m` → `kN·m`.
pub fn pretty(s: &str) -> String {
    // gn (standard gravity) on its own reads as g, as engineers write an acceleration: 3 g. Inside a compound unit
    // (gn·s) it stays gn, where g would read as the gram.
    if s.trim() == "gn" { return "g".into(); }
    let mut out = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '^' => {
                let mut n = String::new();
                if chars.peek() == Some(&'-') { n.push(chars.next().unwrap()); }
                while let Some(&d) = chars.peek() { if d.is_ascii_digit() { n.push(d); chars.next(); } else { break } }
                out.push_str(&n.parse::<i32>().map(sup).unwrap_or(n));
            }
            '*' => out.push('·'),
            _ => out.push(c),
        }
    }
    out
}

/// Every unit for the units list in the window: (symbol, name, group, dimension label).
pub fn list() -> Vec<(&'static str, &'static str, &'static str, String)> {
    UNITS.iter().chain(ABS_TEMPS).map(|u| (u.sym, u.name, u.group, base_label(&u.dim))).collect()
}

/// US customary symbols (the rest are SI or neutral, such as s, A, V, rpm, %).
const US_SYMS: [&str; 41] = ["in", "ft", "yd", "mi", "mil", "lb", "lbm", "oz", "slug", "ton_us", "grain", "°R", "degR", "Δ°F", "delta°F", "deltaF", "°F", "degF", "acre", "gal", "bbl",
    "lbf", "kip", "psi", "ksi", "psf", "psia", "inHg", "inH2O", "BTU", "Btu", "therm", "MMBTU", "hp", "TR", "mph", "fpm", "fps", "gpm", "cfm", "pcf"];
const NEUTRAL: [&str; 52] = ["s", "ms", "µs", "us", "ns", "min", "h", "hr", "day", "week", "yr", "A", "mA", "kA", "µA", "uA", "V", "mV", "kV", "rpm", "rps", "rad", "deg", "°",
    // Electrical and viscosity units are used the same way in both systems.
    "Ω", "ohm", "kΩ", "kohm", "MΩ", "mΩ", "µΩ", "nΩ", "GΩ", "S", "C", "Ah", "mAh", "F", "µF", "uF", "nF", "pF", "H", "mH", "µH", "Wb", "T", "mT", "µT", "G", "cP", "cSt"];

/// Which system a unit expression belongs to: Some(true) for US customary, Some(false) for SI and
/// metric, None when it only uses units common to both (s, A, V, rpm, %).
pub fn system(text: &str) -> Option<bool> {
    let toks = crate::parse::lex(text).ok()?;
    let mut sys = None;
    for (t, _) in toks {
        if let crate::parse::Tok::Id(w) = t {
            if US_SYMS.contains(&w.as_str()) { return Some(true); }
            if !NEUTRAL.contains(&w.as_str()) && w != "%" && w != "ppm" && w != "ppb" { sys = Some(false); }
        }
    }
    sys
}
