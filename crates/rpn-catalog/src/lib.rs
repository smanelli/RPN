//! Catalogo condiviso di conversioni di unità di misura e costanti fisiche per RPN.
//!
//! Crate di soli dati: definizioni e tabelle statiche fruibili da motore, CLI e interfacce grafiche.

/// Una conversione di unità di misura tra un'unità di partenza e un'unità di arrivo.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Conversion {
    pub from: &'static str,
    pub to: &'static str,
    pub symbol_from: &'static str,
    pub symbol_to: &'static str,
    pub kind: ConversionKind,
}

impl Conversion {
    /// Restituisce l'etichetta sintetica per la presentazione nei menu (es. "m → ft").
    #[must_use]
    pub fn menu_label(&self) -> String {
        format!("{} → {}", self.symbol_from, self.symbol_to)
    }
}

/// Il tipo di conversione: lineare (fattore di scala) o affine (fattore di scala + offset).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ConversionKind {
    Linear(f64),
    Affine { scale: f64, offset: f64 },
}

impl ConversionKind {
    /// Applica la conversione al valore numerico dato.
    #[must_use]
    pub fn convert(self, value: f64) -> f64 {
        match self {
            Self::Linear(scale) => value * scale,
            Self::Affine { scale, offset } => value * scale + offset,
        }
    }

    /// Calcola la relazione inversa della conversione.
    ///
    /// Se y = x * scale + offset, allora x = y * (1 / scale) - (offset / scale).
    #[must_use]
    pub fn inverse(self) -> Self {
        match self {
            Self::Linear(scale) => Self::Linear(1.0 / scale),
            Self::Affine { scale, offset } => Self::Affine {
                scale: 1.0 / scale,
                offset: -offset / scale,
            },
        }
    }
}

/// Una famiglia omogenea di conversioni (es. lunghezza, massa, temperatura).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Family {
    pub name: &'static str,
    pub conversions: &'static [Conversion],
}

impl Family {
    /// Restituisce il nome formattato per la presentazione nei menu (es. "Lunghezza", "Massa").
    #[must_use]
    pub fn menu_title(&self) -> String {
        let mut chars = self.name.chars();
        match chars.next() {
            None => String::new(),
            Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        }
    }
}

/// Una costante fisica fondamentale o standard.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Constant {
    pub symbol: &'static str,
    pub name: &'static str,
    pub value: f64,
    pub unit: &'static str,
}

impl Constant {
    /// Restituisce l'etichetta per la presentazione nei menu (es. "c — velocità della luce nel vuoto").
    #[must_use]
    pub fn menu_label(&self) -> String {
        format!("{} — {}", self.symbol, self.name)
    }
}

// ============================================================================
// Conversioni per famiglie
// ============================================================================

// 1. Lunghezza
pub static LUNGHEZZA: &[Conversion] = &[
    Conversion {
        from: "metro",
        to: "piede",
        symbol_from: "m",
        symbol_to: "ft",
        kind: ConversionKind::Linear(1.0 / 0.3048),
    },
    Conversion {
        from: "piede",
        to: "metro",
        symbol_from: "ft",
        symbol_to: "m",
        kind: ConversionKind::Linear(0.3048),
    },
    Conversion {
        from: "pollice",
        to: "centimetro",
        symbol_from: "in",
        symbol_to: "cm",
        kind: ConversionKind::Linear(2.54),
    },
    Conversion {
        from: "centimetro",
        to: "pollice",
        symbol_from: "cm",
        symbol_to: "in",
        kind: ConversionKind::Linear(1.0 / 2.54),
    },
    Conversion {
        from: "miglio",
        to: "chilometro",
        symbol_from: "mi",
        symbol_to: "km",
        kind: ConversionKind::Linear(1.609344),
    },
    Conversion {
        from: "chilometro",
        to: "miglio",
        symbol_from: "km",
        symbol_to: "mi",
        kind: ConversionKind::Linear(1.0 / 1.609344),
    },
    Conversion {
        from: "iarda",
        to: "metro",
        symbol_from: "yd",
        symbol_to: "m",
        kind: ConversionKind::Linear(0.9144),
    },
    Conversion {
        from: "metro",
        to: "iarda",
        symbol_from: "m",
        symbol_to: "yd",
        kind: ConversionKind::Linear(1.0 / 0.9144),
    },
    Conversion {
        from: "miglio nautico",
        to: "chilometro",
        symbol_from: "nmi",
        symbol_to: "km",
        kind: ConversionKind::Linear(1.852),
    },
    Conversion {
        from: "chilometro",
        to: "miglio nautico",
        symbol_from: "km",
        symbol_to: "nmi",
        kind: ConversionKind::Linear(1.0 / 1.852),
    },
];

// 2. Massa
pub static MASSA: &[Conversion] = &[
    Conversion {
        from: "chilogrammo",
        to: "libbra",
        symbol_from: "kg",
        symbol_to: "lb",
        kind: ConversionKind::Linear(1.0 / 0.45359237),
    },
    Conversion {
        from: "libbra",
        to: "chilogrammo",
        symbol_from: "lb",
        symbol_to: "kg",
        kind: ConversionKind::Linear(0.45359237),
    },
    Conversion {
        from: "grammo",
        to: "oncia",
        symbol_from: "g",
        symbol_to: "oz",
        kind: ConversionKind::Linear(1.0 / 28.349523125),
    },
    Conversion {
        from: "oncia",
        to: "grammo",
        symbol_from: "oz",
        symbol_to: "g",
        kind: ConversionKind::Linear(28.349523125),
    },
    Conversion {
        from: "tonnellata",
        to: "chilogrammo",
        symbol_from: "t",
        symbol_to: "kg",
        kind: ConversionKind::Linear(1000.0),
    },
    Conversion {
        from: "chilogrammo",
        to: "tonnellata",
        symbol_from: "kg",
        symbol_to: "t",
        kind: ConversionKind::Linear(0.001),
    },
];

// 3. Temperatura
// Notare: le relazioni sono rigorosamente affini, verificate sui punti fissi.
// °C -> °F: x * 9/5 + 32
// °F -> °C: (x - 32) * 5/9 = x * (5/9) - 160/9
// °C -> K:  x + 273.15
// K -> °C:  x - 273.15
// °F -> K:  (x - 32) * 5/9 + 273.15 = x * (5/9) + (273.15 - 160/9)
// K -> °F:  (x - 273.15) * 9/5 + 32 = x * 1.8 + (32 - 491.67) = x * 1.8 - 459.67
pub static TEMPERATURA: &[Conversion] = &[
    Conversion {
        from: "Celsius",
        to: "Fahrenheit",
        symbol_from: "°C",
        symbol_to: "°F",
        kind: ConversionKind::Affine {
            scale: 9.0 / 5.0,
            offset: 32.0,
        },
    },
    Conversion {
        from: "Fahrenheit",
        to: "Celsius",
        symbol_from: "°F",
        symbol_to: "°C",
        kind: ConversionKind::Affine {
            scale: 5.0 / 9.0,
            offset: -160.0 / 9.0,
        },
    },
    Conversion {
        from: "Celsius",
        to: "Kelvin",
        symbol_from: "°C",
        symbol_to: "K",
        kind: ConversionKind::Affine {
            scale: 1.0,
            offset: 273.15,
        },
    },
    Conversion {
        from: "Kelvin",
        to: "Celsius",
        symbol_from: "K",
        symbol_to: "°C",
        kind: ConversionKind::Affine {
            scale: 1.0,
            offset: -273.15,
        },
    },
    Conversion {
        from: "Fahrenheit",
        to: "Kelvin",
        symbol_from: "°F",
        symbol_to: "K",
        kind: ConversionKind::Affine {
            scale: 5.0 / 9.0,
            offset: 273.15 - (160.0 / 9.0),
        },
    },
    Conversion {
        from: "Kelvin",
        to: "Fahrenheit",
        symbol_from: "K",
        symbol_to: "°F",
        kind: ConversionKind::Affine {
            scale: 9.0 / 5.0,
            offset: 32.0 - (273.15 * 9.0 / 5.0),
        },
    },
];

// 4. Volume
pub static VOLUME: &[Conversion] = &[
    Conversion {
        from: "litro",
        to: "gallone USA",
        symbol_from: "l",
        symbol_to: "gal",
        kind: ConversionKind::Linear(1.0 / 3.785411784),
    },
    Conversion {
        from: "gallone USA",
        to: "litro",
        symbol_from: "gal",
        symbol_to: "l",
        kind: ConversionKind::Linear(3.785411784),
    },
    Conversion {
        from: "litro",
        to: "quarto USA",
        symbol_from: "l",
        symbol_to: "qt",
        kind: ConversionKind::Linear(1.0 / 0.946352946),
    },
    Conversion {
        from: "quarto USA",
        to: "litro",
        symbol_from: "qt",
        symbol_to: "l",
        kind: ConversionKind::Linear(0.946352946),
    },
    Conversion {
        from: "metro cubo",
        to: "litro",
        symbol_from: "m3",
        symbol_to: "l",
        kind: ConversionKind::Linear(1000.0),
    },
    Conversion {
        from: "litro",
        to: "metro cubo",
        symbol_from: "l",
        symbol_to: "m3",
        kind: ConversionKind::Linear(0.001),
    },
    Conversion {
        from: "millilitro",
        to: "oncia fluida USA",
        symbol_from: "ml",
        symbol_to: "fl-oz",
        kind: ConversionKind::Linear(1.0 / 29.5735295625),
    },
    Conversion {
        from: "oncia fluida USA",
        to: "millilitro",
        symbol_from: "fl-oz",
        symbol_to: "ml",
        kind: ConversionKind::Linear(29.5735295625),
    },
];

// 5. Velocità
pub static VELOCITA: &[Conversion] = &[
    Conversion {
        from: "chilometri orari",
        to: "metri al secondo",
        symbol_from: "km/h",
        symbol_to: "m/s",
        kind: ConversionKind::Linear(1.0 / 3.6),
    },
    Conversion {
        from: "metri al secondo",
        to: "chilometri orari",
        symbol_from: "m/s",
        symbol_to: "km/h",
        kind: ConversionKind::Linear(3.6),
    },
    Conversion {
        from: "miglia orarie",
        to: "chilometri orari",
        symbol_from: "mph",
        symbol_to: "km/h",
        kind: ConversionKind::Linear(1.609344),
    },
    Conversion {
        from: "chilometri orari",
        to: "miglia orarie",
        symbol_from: "km/h",
        symbol_to: "mph",
        kind: ConversionKind::Linear(1.0 / 1.609344),
    },
    Conversion {
        from: "nodi",
        to: "chilometri orari",
        symbol_from: "kn",
        symbol_to: "km/h",
        kind: ConversionKind::Linear(1.852),
    },
    Conversion {
        from: "chilometri orari",
        to: "nodi",
        symbol_from: "km/h",
        symbol_to: "kn",
        kind: ConversionKind::Linear(1.0 / 1.852),
    },
];

// 6. Pressione
pub static PRESSIONE: &[Conversion] = &[
    Conversion {
        from: "bar",
        to: "libbre per pollice quadro",
        symbol_from: "bar",
        symbol_to: "psi",
        kind: ConversionKind::Linear(100_000.0 / 6894.757293168),
    },
    Conversion {
        from: "libbre per pollice quadro",
        to: "bar",
        symbol_from: "psi",
        symbol_to: "bar",
        kind: ConversionKind::Linear(6894.757293168 / 100_000.0),
    },
    Conversion {
        from: "atmosfera",
        to: "chilopascal",
        symbol_from: "atm",
        symbol_to: "kPa",
        kind: ConversionKind::Linear(101.325),
    },
    Conversion {
        from: "chilopascal",
        to: "atmosfera",
        symbol_from: "kPa",
        symbol_to: "atm",
        kind: ConversionKind::Linear(1.0 / 101.325),
    },
    Conversion {
        from: "bar",
        to: "atmosfera",
        symbol_from: "bar",
        symbol_to: "atm",
        kind: ConversionKind::Linear(1.0 / 1.01325),
    },
    Conversion {
        from: "atmosfera",
        to: "bar",
        symbol_from: "atm",
        symbol_to: "bar",
        kind: ConversionKind::Linear(1.01325),
    },
    Conversion {
        from: "torr",
        to: "chilopascal",
        symbol_from: "torr",
        symbol_to: "kPa",
        kind: ConversionKind::Linear(101.325 / 760.0),
    },
    Conversion {
        from: "chilopascal",
        to: "torr",
        symbol_from: "kPa",
        symbol_to: "torr",
        kind: ConversionKind::Linear(760.0 / 101.325),
    },
];

// 7. Energia
pub static ENERGIA: &[Conversion] = &[
    Conversion {
        from: "joule",
        to: "caloria",
        symbol_from: "J",
        symbol_to: "cal",
        kind: ConversionKind::Linear(1.0 / 4.184),
    },
    Conversion {
        from: "caloria",
        to: "joule",
        symbol_from: "cal",
        symbol_to: "J",
        kind: ConversionKind::Linear(4.184),
    },
    Conversion {
        from: "chilowattora",
        to: "megajoule",
        symbol_from: "kWh",
        symbol_to: "MJ",
        kind: ConversionKind::Linear(3.6),
    },
    Conversion {
        from: "megajoule",
        to: "chilowattora",
        symbol_from: "MJ",
        symbol_to: "kWh",
        kind: ConversionKind::Linear(1.0 / 3.6),
    },
    Conversion {
        from: "elettronvolt",
        to: "joule",
        symbol_from: "eV",
        symbol_to: "J",
        kind: ConversionKind::Linear(1.602176634e-19),
    },
    Conversion {
        from: "joule",
        to: "elettronvolt",
        symbol_from: "J",
        symbol_to: "eV",
        kind: ConversionKind::Linear(1.0 / 1.602176634e-19),
    },
    Conversion {
        from: "BTU",
        to: "chilojoule",
        symbol_from: "btu",
        symbol_to: "kJ",
        kind: ConversionKind::Linear(1.05505585262),
    },
    Conversion {
        from: "chilojoule",
        to: "BTU",
        symbol_from: "kJ",
        symbol_to: "btu",
        kind: ConversionKind::Linear(1.0 / 1.05505585262),
    },
];

// 8. Angolo
pub static ANGOLO: &[Conversion] = &[
    Conversion {
        from: "gradi",
        to: "radianti",
        symbol_from: "deg",
        symbol_to: "rad",
        kind: ConversionKind::Linear(std::f64::consts::PI / 180.0),
    },
    Conversion {
        from: "radianti",
        to: "gradi",
        symbol_from: "rad",
        symbol_to: "deg",
        kind: ConversionKind::Linear(180.0 / std::f64::consts::PI),
    },
    Conversion {
        from: "gradi",
        to: "gon",
        symbol_from: "deg",
        symbol_to: "grad",
        kind: ConversionKind::Linear(10.0 / 9.0),
    },
    Conversion {
        from: "gon",
        to: "gradi",
        symbol_from: "grad",
        symbol_to: "deg",
        kind: ConversionKind::Linear(0.9),
    },
    Conversion {
        from: "radianti",
        to: "gon",
        symbol_from: "rad",
        symbol_to: "grad",
        kind: ConversionKind::Linear(200.0 / std::f64::consts::PI),
    },
    Conversion {
        from: "gon",
        to: "radianti",
        symbol_from: "grad",
        symbol_to: "rad",
        kind: ConversionKind::Linear(std::f64::consts::PI / 200.0),
    },
];

// 9. Tempo
pub static TEMPO: &[Conversion] = &[
    Conversion {
        from: "ora",
        to: "minuto",
        symbol_from: "h",
        symbol_to: "min",
        kind: ConversionKind::Linear(60.0),
    },
    Conversion {
        from: "minuto",
        to: "ora",
        symbol_from: "min",
        symbol_to: "h",
        kind: ConversionKind::Linear(1.0 / 60.0),
    },
    Conversion {
        from: "minuto",
        to: "secondo",
        symbol_from: "min",
        symbol_to: "s",
        kind: ConversionKind::Linear(60.0),
    },
    Conversion {
        from: "secondo",
        to: "minuto",
        symbol_from: "s",
        symbol_to: "min",
        kind: ConversionKind::Linear(1.0 / 60.0),
    },
    Conversion {
        from: "giorno",
        to: "ora",
        symbol_from: "d",
        symbol_to: "h",
        kind: ConversionKind::Linear(24.0),
    },
    Conversion {
        from: "ora",
        to: "giorno",
        symbol_from: "h",
        symbol_to: "d",
        kind: ConversionKind::Linear(1.0 / 24.0),
    },
    Conversion {
        from: "secondo",
        to: "millisecondo",
        symbol_from: "s",
        symbol_to: "ms",
        kind: ConversionKind::Linear(1000.0),
    },
    Conversion {
        from: "millisecondo",
        to: "secondo",
        symbol_from: "ms",
        symbol_to: "s",
        kind: ConversionKind::Linear(0.001),
    },
];

// 10. Dati
pub static DATI: &[Conversion] = &[
    Conversion {
        from: "gigabyte",
        to: "mebibyte",
        symbol_from: "GB",
        symbol_to: "MiB",
        kind: ConversionKind::Linear(1_000_000_000.0 / 1_048_576.0),
    },
    Conversion {
        from: "mebibyte",
        to: "gigabyte",
        symbol_from: "MiB",
        symbol_to: "GB",
        kind: ConversionKind::Linear(1_048_576.0 / 1_000_000_000.0),
    },
    Conversion {
        from: "megabyte",
        to: "mebibyte",
        symbol_from: "MB",
        symbol_to: "MiB",
        kind: ConversionKind::Linear(1_000_000.0 / 1_048_576.0),
    },
    Conversion {
        from: "mebibyte",
        to: "megabyte",
        symbol_from: "MiB",
        symbol_to: "MB",
        kind: ConversionKind::Linear(1_048_576.0 / 1_000_000.0),
    },
    Conversion {
        from: "chilobyte",
        to: "kibibyte",
        symbol_from: "KB",
        symbol_to: "KiB",
        kind: ConversionKind::Linear(1000.0 / 1024.0),
    },
    Conversion {
        from: "kibibyte",
        to: "chilobyte",
        symbol_from: "KiB",
        symbol_to: "KB",
        kind: ConversionKind::Linear(1024.0 / 1000.0),
    },
    Conversion {
        from: "gigabyte",
        to: "gibibyte",
        symbol_from: "GB",
        symbol_to: "GiB",
        kind: ConversionKind::Linear(1_000_000_000.0 / 1_073_741_824.0),
    },
    Conversion {
        from: "gibibyte",
        to: "gigabyte",
        symbol_from: "GiB",
        symbol_to: "GB",
        kind: ConversionKind::Linear(1_073_741_824.0 / 1_000_000_000.0),
    },
    Conversion {
        from: "terabyte",
        to: "tebibyte",
        symbol_from: "TB",
        symbol_to: "TiB",
        kind: ConversionKind::Linear(1e12 / 1_099_511_627_776.0),
    },
    Conversion {
        from: "tebibyte",
        to: "terabyte",
        symbol_from: "TiB",
        symbol_to: "TB",
        kind: ConversionKind::Linear(1_099_511_627_776.0 / 1e12),
    },
    Conversion {
        from: "byte",
        to: "bit",
        symbol_from: "B",
        symbol_to: "b",
        kind: ConversionKind::Linear(8.0),
    },
    Conversion {
        from: "bit",
        to: "byte",
        symbol_from: "b",
        symbol_to: "B",
        kind: ConversionKind::Linear(0.125),
    },
];

/// Tutte le famiglie di conversione supportate.
pub static FAMILIES: &[Family] = &[
    Family {
        name: "lunghezza",
        conversions: LUNGHEZZA,
    },
    Family {
        name: "massa",
        conversions: MASSA,
    },
    Family {
        name: "temperatura",
        conversions: TEMPERATURA,
    },
    Family {
        name: "volume",
        conversions: VOLUME,
    },
    Family {
        name: "velocità",
        conversions: VELOCITA,
    },
    Family {
        name: "pressione",
        conversions: PRESSIONE,
    },
    Family {
        name: "energia",
        conversions: ENERGIA,
    },
    Family {
        name: "angolo",
        conversions: ANGOLO,
    },
    Family {
        name: "tempo",
        conversions: TEMPO,
    },
    Family {
        name: "dati",
        conversions: DATI,
    },
];

/// Tabella piatta di tutte le conversioni per indicizzazione immediata `u16`.
pub static CONVERSIONS: &[Conversion] = &[
    // Lunghezza
    LUNGHEZZA[0],
    LUNGHEZZA[1],
    LUNGHEZZA[2],
    LUNGHEZZA[3],
    LUNGHEZZA[4],
    LUNGHEZZA[5],
    LUNGHEZZA[6],
    LUNGHEZZA[7],
    LUNGHEZZA[8],
    LUNGHEZZA[9],
    // Massa
    MASSA[0],
    MASSA[1],
    MASSA[2],
    MASSA[3],
    MASSA[4],
    MASSA[5],
    // Temperatura
    TEMPERATURA[0],
    TEMPERATURA[1],
    TEMPERATURA[2],
    TEMPERATURA[3],
    TEMPERATURA[4],
    TEMPERATURA[5],
    // Volume
    VOLUME[0],
    VOLUME[1],
    VOLUME[2],
    VOLUME[3],
    VOLUME[4],
    VOLUME[5],
    VOLUME[6],
    VOLUME[7],
    // Velocità
    VELOCITA[0],
    VELOCITA[1],
    VELOCITA[2],
    VELOCITA[3],
    VELOCITA[4],
    VELOCITA[5],
    // Pressione
    PRESSIONE[0],
    PRESSIONE[1],
    PRESSIONE[2],
    PRESSIONE[3],
    PRESSIONE[4],
    PRESSIONE[5],
    PRESSIONE[6],
    PRESSIONE[7],
    // Energia
    ENERGIA[0],
    ENERGIA[1],
    ENERGIA[2],
    ENERGIA[3],
    ENERGIA[4],
    ENERGIA[5],
    ENERGIA[6],
    ENERGIA[7],
    // Angolo
    ANGOLO[0],
    ANGOLO[1],
    ANGOLO[2],
    ANGOLO[3],
    ANGOLO[4],
    ANGOLO[5],
    // Tempo
    TEMPO[0],
    TEMPO[1],
    TEMPO[2],
    TEMPO[3],
    TEMPO[4],
    TEMPO[5],
    TEMPO[6],
    TEMPO[7],
    // Dati
    DATI[0],
    DATI[1],
    DATI[2],
    DATI[3],
    DATI[4],
    DATI[5],
    DATI[6],
    DATI[7],
    DATI[8],
    DATI[9],
    DATI[10],
    DATI[11],
];

// ============================================================================
// Costanti fisiche
// ============================================================================

/// Costanti fisiche fondamentali e standard.
///
/// I primi 5 valori (c, h, e, k_B, N_A) sono esatti per definizione del Sistema Internazionale (SI 2019).
pub static CONSTANTS: &[Constant] = &[
    Constant {
        symbol: "c",
        name: "velocità della luce nel vuoto",
        value: 299_792_458.0,
        unit: "m/s",
    },
    Constant {
        symbol: "h",
        name: "costante di Planck",
        value: 6.626_070_15e-34,
        unit: "J·s",
    },
    Constant {
        symbol: "e",
        name: "carica elementare",
        value: 1.602_176_634e-19,
        unit: "C",
    },
    Constant {
        symbol: "k_B",
        name: "costante di Boltzmann",
        value: 1.380_649e-23,
        unit: "J/K",
    },
    Constant {
        symbol: "N_A",
        name: "costante di Avogadro",
        value: 6.022_140_76e23,
        unit: "1/mol",
    },
    Constant {
        symbol: "g",
        name: "accelerazione di gravità standard",
        value: 9.80665,
        unit: "m/s²",
    },
    Constant {
        symbol: "G",
        name: "costante di gravitazione universale",
        value: 6.67430e-11,
        unit: "m³/(kg·s²)",
    },
    Constant {
        symbol: "m_e",
        name: "massa a riposo dell'elettrone",
        value: 9.109_383_701_5e-31,
        unit: "kg",
    },
    Constant {
        symbol: "m_p",
        name: "massa a riposo del protone",
        value: 1.672_621_923_69e-27,
        unit: "kg",
    },
    Constant {
        symbol: "R",
        name: "costante universale dei gas",
        value: 8.314_462_618_153_24,
        unit: "J/(mol·K)",
    },
];

// ============================================================================
// Funzioni di accesso e ricerca
// ============================================================================

/// Restituisce la conversione all'indice dato, o `None` se fuori catalogo.
#[must_use]
pub fn get_conversion(index: u16) -> Option<&'static Conversion> {
    CONVERSIONS.get(index as usize)
}

/// Trova l'indice `u16` della conversione all'interno della tabella piatta `CONVERSIONS`.
#[must_use]
pub fn find_conversion_index(conv: &Conversion) -> Option<u16> {
    CONVERSIONS.iter().position(|c| c == conv).map(|i| i as u16)
}

/// Restituisce la famiglia di appartenenza della conversione all'indice dato, o `None`.
#[must_use]
pub fn get_conversion_family(index: u16) -> Option<&'static str> {
    let conv = get_conversion(index)?;
    for family in FAMILIES {
        for c in family.conversions {
            if c == conv {
                return Some(family.name);
            }
        }
    }
    None
}

/// Restituisce la costante all'indice dato, o `None` se fuori catalogo.
#[must_use]
pub fn get_constant(index: u16) -> Option<&'static Constant> {
    CONSTANTS.get(index as usize)
}

/// Trova l'indice `u16` della costante all'interno di `CONSTANTS`.
#[must_use]
pub fn find_constant_index(c: &Constant) -> Option<u16> {
    CONSTANTS.iter().position(|k| k == c).map(|i| i as u16)
}

/// Errore di ricerca conversione nel catalogo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConversionLookupError {
    UnknownFromUnit(String),
    UnknownToUnit(String),
    NoConversion { from: String, to: String },
}

/// Normalizza o confronta un token unità con un simbolo/nome noto.
fn matches_unit(token: &str, symbol: &str, name: &str) -> bool {
    let t = token.trim();
    if t == symbol {
        return true;
    }
    // "B" (byte) e "b" (bit) si distinguono per maiuscolo/minuscolo
    if (symbol == "B" && t == "b") || (symbol == "b" && t == "B") {
        return false;
    }
    if t.eq_ignore_ascii_case(name) {
        return true;
    }
    if symbol != "B" && symbol != "b" && t.eq_ignore_ascii_case(symbol) {
        return true;
    }
    // Tolleranza per gradi Celsius e Fahrenheit (es. "C", "F", "degC", "degF")
    if symbol == "°C"
        && (t.eq_ignore_ascii_case("C")
            || t.eq_ignore_ascii_case("degC")
            || t.eq_ignore_ascii_case("celsius"))
    {
        return true;
    }
    if symbol == "°F"
        && (t.eq_ignore_ascii_case("F")
            || t.eq_ignore_ascii_case("degF")
            || t.eq_ignore_ascii_case("fahrenheit"))
    {
        return true;
    }
    if symbol == "K" && (t.eq_ignore_ascii_case("kelvin") || t.eq_ignore_ascii_case("degK")) {
        return true;
    }
    false
}

/// Verifica se il token rappresenta una qualsiasi unità di misura conosciuta.
#[must_use]
pub fn is_known_unit(token: &str) -> bool {
    for c in CONVERSIONS {
        if matches_unit(token, c.symbol_from, c.from) || matches_unit(token, c.symbol_to, c.to) {
            return true;
        }
    }
    false
}

/// Cerca una conversione dato il token di partenza e quello di arrivo.
pub fn find_conversion(from: &str, to: &str) -> Result<u16, ConversionLookupError> {
    let from_known = is_known_unit(from);
    let to_known = is_known_unit(to);

    if !from_known {
        return Err(ConversionLookupError::UnknownFromUnit(from.to_string()));
    }
    if !to_known {
        return Err(ConversionLookupError::UnknownToUnit(to.to_string()));
    }

    for (i, c) in CONVERSIONS.iter().enumerate() {
        if matches_unit(from, c.symbol_from, c.from) && matches_unit(to, c.symbol_to, c.to) {
            return Ok(i as u16);
        }
    }

    Err(ConversionLookupError::NoConversion {
        from: from.to_string(),
        to: to.to_string(),
    })
}

/// Cerca una costante dato il suo simbolo.
#[must_use]
pub fn find_constant(symbol: &str) -> Option<u16> {
    let s = symbol.trim();
    // Ricerca per corrispondenza esatta di case se distingue g da G
    if s == "g" {
        return Some(5);
    }
    if s == "G" {
        return Some(6);
    }

    for (i, c) in CONSTANTS.iter().enumerate() {
        if c.symbol == s {
            return Some(i as u16);
        }
    }

    // Varianti case-insensitive o con/senza underscore
    for (i, c) in CONSTANTS.iter().enumerate() {
        if i == 5 || i == 6 {
            continue; // già gestite sopra per preservare g vs G
        }
        if c.symbol.eq_ignore_ascii_case(s) {
            return Some(i as u16);
        }
        // Aliasing comuni: "kB" <-> "k_B", "NA" <-> "N_A", "me" <-> "m_e", "mp" <-> "m_p"
        let stripped = c.symbol.replace('_', "");
        let s_stripped = s.replace('_', "");
        if stripped.eq_ignore_ascii_case(&s_stripped) {
            return Some(i as u16);
        }
    }

    None
}

// ============================================================================
// Test di consistenza del catalogo
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_all_families_and_conversions_consistent() {
        // Verifica che tutte le conversioni siano valide, con campi non vuoti
        // e scale finite e non nulle.
        for (idx, c) in CONVERSIONS.iter().enumerate() {
            assert!(
                !c.from.is_empty(),
                "campo 'from' vuoto alla conversione #{idx}"
            );
            assert!(!c.to.is_empty(), "campo 'to' vuoto alla conversione #{idx}");
            assert!(
                !c.symbol_from.is_empty(),
                "campo 'symbol_from' vuoto alla conversione #{idx}"
            );
            assert!(
                !c.symbol_to.is_empty(),
                "campo 'symbol_to' vuoto alla conversione #{idx}"
            );

            match c.kind {
                ConversionKind::Linear(scale) => {
                    assert!(
                        scale.is_finite() && scale > 0.0,
                        "scala non valida per conversione #{idx} ({} -> {}): {scale}",
                        c.symbol_from,
                        c.symbol_to
                    );
                }
                ConversionKind::Affine { scale, offset } => {
                    assert!(
                        scale.is_finite() && scale != 0.0,
                        "scala non valida per affine #{idx}: {scale}"
                    );
                    assert!(offset.is_finite(), "offset non finito per affine #{idx}");
                }
            }

            // Per ogni conversione, deve esistere il senso inverso nel catalogo
            let inv_idx = find_conversion(c.symbol_to, c.symbol_from).unwrap_or_else(|_| {
                panic!(
                    "senso inverso mancante per {} -> {}",
                    c.symbol_from, c.symbol_to
                )
            });
            let inv = get_conversion(inv_idx).expect("inversa esistente");
            assert_eq!(inv.symbol_from, c.symbol_to);
            assert_eq!(inv.symbol_to, c.symbol_from);
        }

        // Verifica che ogni famiglia contenga almeno 2 coppie nei due sensi (>= 4 voci)
        assert_eq!(FAMILIES.len(), 10, "devono esserci almeno 10 famiglie");
        for fam in FAMILIES {
            assert!(
                fam.conversions.len() >= 4,
                "famiglia '{}' ha meno di 4 conversioni: {}",
                fam.name,
                fam.conversions.len()
            );
        }

        // Verifica che CONVERSIONS contenga la somma esatta di tutte le famiglie
        let total_fam_convs: usize = FAMILIES.iter().map(|f| f.conversions.len()).sum();
        assert_eq!(
            CONVERSIONS.len(),
            total_fam_convs,
            "CONVERSIONS non coincide con la somma delle famiglie"
        );
    }

    #[test]
    fn test_si_constants_exact_values() {
        // I 5 valori definiti per legge dal SI 2019 devono essere ESATTI (confronto diretto bit a bit)
        let c = get_constant(0).expect("costante c");
        assert_eq!(c.symbol, "c");
        assert_eq!(c.value, 299_792_458.0);

        let h = get_constant(1).expect("costante h");
        assert_eq!(h.symbol, "h");
        assert_eq!(h.value, 6.626_070_15e-34);

        let e = get_constant(2).expect("costante e");
        assert_eq!(e.symbol, "e");
        assert_eq!(e.value, 1.602_176_634e-19);

        let kb = get_constant(3).expect("costante k_B");
        assert_eq!(kb.symbol, "k_B");
        assert_eq!(kb.value, 1.380_649e-23);

        let na = get_constant(4).expect("costante N_A");
        assert_eq!(na.symbol, "N_A");
        assert_eq!(na.value, 6.022_140_76e23);

        // Altre costanti richieste
        let g = get_constant(5).expect("costante g");
        assert_eq!(g.symbol, "g");
        assert_eq!(g.value, 9.80665);

        let big_g = get_constant(6).expect("costante G");
        assert_eq!(big_g.symbol, "G");
        assert_eq!(big_g.value, 6.67430e-11);

        let me = get_constant(7).expect("costante m_e");
        assert_eq!(me.symbol, "m_e");
        assert_eq!(me.value, 9.109_383_701_5e-31);

        let mp = get_constant(8).expect("costante m_p");
        assert_eq!(mp.symbol, "m_p");
        assert_eq!(mp.value, 1.672_621_923_69e-27);

        let r = get_constant(9).expect("costante R");
        assert_eq!(r.symbol, "R");
        assert_eq!(r.value, 8.314_462_618_153_24);

        for const_def in CONSTANTS {
            assert!(!const_def.symbol.is_empty());
            assert!(!const_def.name.is_empty());
            assert!(!const_def.unit.is_empty());
            assert!(const_def.value.is_finite() && const_def.value != 0.0);
        }
    }

    #[test]
    fn test_lookup_aliases() {
        assert_eq!(find_constant("c"), Some(0));
        assert_eq!(find_constant("C"), Some(0));
        assert_eq!(find_constant("h"), Some(1));
        assert_eq!(find_constant("e"), Some(2));
        assert_eq!(find_constant("k_B"), Some(3));
        assert_eq!(find_constant("kb"), Some(3));
        assert_eq!(find_constant("kB"), Some(3));
        assert_eq!(find_constant("N_A"), Some(4));
        assert_eq!(find_constant("na"), Some(4));
        assert_eq!(find_constant("g"), Some(5));
        assert_eq!(find_constant("G"), Some(6));
        assert_eq!(find_constant("me"), Some(7));
        assert_eq!(find_constant("m_e"), Some(7));
        assert_eq!(find_constant("mp"), Some(8));
        assert_eq!(find_constant("m_p"), Some(8));
        assert_eq!(find_constant("R"), Some(9));
        assert_eq!(find_constant("non_esisto"), None);

        // Lookup conversioni
        assert!(find_conversion("m", "ft").is_ok());
        assert!(find_conversion("ft", "m").is_ok());
        assert!(find_conversion("C", "F").is_ok());
        assert!(find_conversion("°C", "°F").is_ok());
        assert!(find_conversion("celsius", "fahrenheit").is_ok());
        assert!(find_conversion("F", "C").is_ok());
        assert!(find_conversion("C", "K").is_ok());
        assert!(find_conversion("K", "C").is_ok());

        assert_eq!(
            find_conversion("ignoto", "m"),
            Err(ConversionLookupError::UnknownFromUnit("ignoto".to_string()))
        );
        assert_eq!(
            find_conversion("m", "ignoto"),
            Err(ConversionLookupError::UnknownToUnit("ignoto".to_string()))
        );
        assert_eq!(
            find_conversion("m", "kg"),
            Err(ConversionLookupError::NoConversion {
                from: "m".to_string(),
                to: "kg".to_string()
            })
        );
    }

    #[test]
    fn test_specific_conversions_and_roundtrips() {
        // Valori lineari specificati dalla traccia con valori attesi dichiarati
        // 1 m → ft (3,28084): definizione esatta 1 ft = 0.3048 m -> 1/0.3048 = 3.2808398950131233...
        let m_to_ft = get_conversion(find_conversion("m", "ft").unwrap()).unwrap();
        let ft = m_to_ft.kind.convert(1.0);
        let expected_ft = 1.0 / 0.3048;
        assert!((ft - expected_ft).abs() < 1e-12);
        assert!((ft - 3.280839895013123).abs() < 1e-12);

        // 1 kg → lb (2,20462): definizione esatta 1 lb = 0.45359237 kg -> 1/0.45359237 = 2.2046226218487757...
        let kg_to_lb = get_conversion(find_conversion("kg", "lb").unwrap()).unwrap();
        let lb = kg_to_lb.kind.convert(1.0);
        let expected_lb = 1.0 / 0.45359237;
        assert!((lb - expected_lb).abs() < 1e-12);
        assert!((lb - 2.2046226218487757).abs() < 1e-12);

        // 1 km/h → m/s (0,2777…): 1 km/h = 1000 m / 3600 s = 1/3.6 = 0.2777777777777778...
        let kmh_to_ms = get_conversion(find_conversion("km/h", "m/s").unwrap()).unwrap();
        let ms = kmh_to_ms.kind.convert(1.0);
        let expected_ms = 1.0 / 3.6;
        assert!((ms - expected_ms).abs() < 1e-12);

        // 1 mi → km (1,609344): esatto per accordo internazionale 1959
        let mi_to_km = get_conversion(find_conversion("mi", "km").unwrap()).unwrap();
        let km = mi_to_km.kind.convert(1.0);
        assert_eq!(km, 1.609344);

        // 1 in → cm (2,54): esatto per definizione (25.4 mm)
        let in_to_cm = get_conversion(find_conversion("in", "cm").unwrap()).unwrap();
        let cm = in_to_cm.kind.convert(1.0);
        assert_eq!(cm, 2.54);

        // 1 GB → MiB (953,674…): 10^9 / 2^20 = 1_000_000_000 / 1_048_576 = 953.67431640625 esatto in IEEE 754
        let gb_to_mib = get_conversion(find_conversion("GB", "MiB").unwrap()).unwrap();
        let mib = gb_to_mib.kind.convert(1.0);
        assert_eq!(mib, 953.67431640625);

        // Punti fissi di temperatura
        let c_to_f = get_conversion(find_conversion("°C", "°F").unwrap()).unwrap();
        assert_eq!(c_to_f.kind.convert(0.0), 32.0);
        assert_eq!(c_to_f.kind.convert(100.0), 212.0);

        let c_to_k = get_conversion(find_conversion("°C", "K").unwrap()).unwrap();
        assert_eq!(c_to_k.kind.convert(0.0), 273.15);

        // Giro completo temperatura: °C → °F → °C
        // Tolleranza dichiarata: 1e-12 (l'aritmetica f64 su frazioni non diadiche come 5/9 accumula ~1-2 ulp).
        let f_to_c = get_conversion(find_conversion("°F", "°C").unwrap()).unwrap();
        let t_c = 37.0;
        let t_f = c_to_f.kind.convert(t_c);
        let t_c_back = f_to_c.kind.convert(t_f);
        assert!((t_c_back - t_c).abs() < 1e-12);

        // Giro completo lineare: 1 m → ft → m
        // Tolleranza dichiarata: 1e-14 (giustificata da IEEE 754 double precision con epsilon 2.22e-16;
        // una divisione e una moltiplicazione accumulano meno di 5e-16 di errore relativo).
        let ft_to_m = get_conversion(find_conversion("ft", "m").unwrap()).unwrap();
        let m_init = 1.0;
        let ft_val = m_to_ft.kind.convert(m_init);
        let m_back = ft_to_m.kind.convert(ft_val);
        assert!((m_back - m_init).abs() < 1e-14);
    }

    #[test]
    fn test_menu_presentation_and_index_lookup() {
        // Verifica che tutte le famiglie abbiano un titolo non vuoto con iniziale maiuscola
        for fam in FAMILIES {
            let title = fam.menu_title();
            assert!(!title.is_empty());
            assert!(title.chars().next().unwrap().is_uppercase());
        }

        // Verifica che tutte le conversioni abbiano etichetta formato "from → to"
        for (i, conv) in CONVERSIONS.iter().enumerate() {
            let label = conv.menu_label();
            assert_eq!(label, format!("{} → {}", conv.symbol_from, conv.symbol_to));
            assert_eq!(find_conversion_index(conv), Some(i as u16));
        }

        // Verifica che tutte le costanti abbiano etichetta formato "simbolo — nome"
        for (i, c) in CONSTANTS.iter().enumerate() {
            let label = c.menu_label();
            assert_eq!(label, format!("{} — {}", c.symbol, c.name));
            assert_eq!(find_constant_index(c), Some(i as u16));
        }
    }
}
