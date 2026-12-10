//! Estrae in JSON la tavola dei tasti delle tre viste, per il banco di prova del layout.
//!
//! Uso: `cargo run -p rpn-layout --example dump_layout -- [percorso.json]`
//! (senza argomento scrive `tools/layout/dump.json` rispetto alla directory corrente).
//!
//! I numeri vengono dalle stesse funzioni che usano le tre UI (`buttons_for_view`), quindi
//! il banco di prova non puo' mostrare una tavola diversa da quella vera. In piu' il dump
//! dichiara il **gruppo** di appartenenza di ogni tasto (la funzione che lo produce), perche'
//! e' il gruppo — non il singolo tasto — a essere pilotato da una costante in `geometry.rs`.
//!
//! L'esempio verifica da solo che la somma dei gruppi coincida, tasto per tasto, con
//! `buttons_for_view(mode)`: se i due elenchi divergono, si ferma invece di produrre un dump
//! che mente.
//!
//! Coordinate: canoniche di `rpn-layout`, origine in **basso a sinistra** — come le UI le
//! ricevono. Il ribaltamento per il disegno (origine in alto) lo fa chi consuma il JSON,
//! con la formula delle UI: `y_alto = window_height - y - height`.

use std::fmt::Write as _;

use rpn_core::AngleMode;
use rpn_layout::{
    ButtonSpec, ViewMode, angle_button_spec_for_mode, base_button_specs, bit_op_button_specs,
    bit_row_specs, buttons_for_view, capsule_button_specs_for_mode, hex_button_specs,
    keypad_button_specs_for_mode, memory_button_specs_for_mode, scientific_button_specs,
    second_button_spec_for_mode, toggle_button_spec,
};

struct Group {
    /// Nome breve usato dal banco di prova per raggruppare e per le guide di allineamento.
    name: &'static str,
    /// La funzione di `rpn-layout` da cui escono questi tasti: e' qui che si va a cambiare.
    source: &'static str,
    buttons: Vec<ButtonSpec>,
}

/// L'ordine dei gruppi replica esattamente `rpn_layout::buttons_for_view`, altrimenti il
/// controllo di coerenza in fondo fallisce (ed e' voluto).
fn groups_for(mode: ViewMode) -> Vec<Group> {
    let mut groups = vec![Group {
        name: "keypad",
        source: "keypad_button_specs_for_mode",
        buttons: keypad_button_specs_for_mode(mode),
    }];

    match mode {
        ViewMode::Standard => {
            groups.push(Group {
                name: "capsule",
                source: "capsule_button_specs",
                buttons: capsule_button_specs_for_mode(mode).to_vec(),
            });
        }
        ViewMode::Scientific => {
            groups.push(Group {
                name: "capsule",
                source: "capsule_button_specs",
                buttons: capsule_button_specs_for_mode(mode).to_vec(),
            });
            groups.push(Group {
                name: "scientific",
                source: "scientific_button_specs",
                buttons: scientific_button_specs().to_vec(),
            });
        }
        ViewMode::Programmer => {
            groups.push(Group {
                name: "hex",
                source: "hex_button_specs",
                buttons: hex_button_specs().to_vec(),
            });
            groups.push(Group {
                name: "bit_op",
                source: "bit_op_button_specs",
                buttons: bit_op_button_specs().to_vec(),
            });
            groups.push(Group {
                name: "capsule",
                source: "capsule_button_specs_for_mode",
                buttons: capsule_button_specs_for_mode(mode).to_vec(),
            });
        }
    }

    groups.push(Group {
        name: "memory",
        source: "memory_button_specs_for_mode",
        buttons: memory_button_specs_for_mode(mode).to_vec(),
    });

    if mode == ViewMode::Programmer {
        groups.push(Group {
            name: "base",
            source: "base_button_specs",
            buttons: base_button_specs().to_vec(),
        });
        groups.push(Group {
            name: "bit_row",
            source: "bit_row_specs",
            buttons: bit_row_specs().to_vec(),
        });
    }

    groups.push(Group {
        name: "second",
        source: "second_button_spec_for_mode",
        buttons: vec![second_button_spec_for_mode(mode)],
    });
    groups.push(Group {
        name: "toggle",
        source: "toggle_button_spec",
        buttons: vec![toggle_button_spec(mode)],
    });
    groups.push(Group {
        name: "angle",
        source: "angle_button_spec_for_mode",
        buttons: vec![angle_button_spec_for_mode(mode, AngleMode::Deg)],
    });

    groups
}

fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out
}

fn num(v: f64) -> String {
    // Mezzo punto e' il massimo che serve: tutte le misure della tavola sono multiple di 0.5.
    if (v - v.round()).abs() < 1e-9 {
        format!("{}", v.round() as i64)
    } else {
        format!("{v:.1}")
    }
}

fn json_button(spec: &ButtonSpec, index: usize, out: &mut String) {
    let _ = write!(
        out,
        "      {{\"i\":{index},\"title\":\"{}\",\"tooltip\":\"{}\",\"shortcut\":\"{}\",\
         \"orange\":{},\"font\":{},\"x\":{},\"y\":{},\"w\":{},\"h\":{}}}",
        esc(spec.title),
        esc(spec.tooltip),
        esc(spec.shortcut),
        spec.is_orange,
        num(spec.font_size),
        num(spec.x),
        num(spec.y),
        num(spec.width),
        num(spec.height),
    );
}

fn json_view(mode: ViewMode, out: &mut String) {
    let groups = groups_for(mode);
    let w = mode.window_width();
    let h = mode.window_height();

    let _ = write!(
        out,
        "  {{\"mode\":\"{}\",\"label\":\"{}\",\"window\":{{\"w\":{},\"h\":{}}},\
         \"display\":{{\"x\":{},\"w\":{},\"base_y\":{},\"rows\":[{},{},{},{}]}},\
         \"groups\":[",
        mode.as_str(),
        match mode {
            ViewMode::Standard => "Standard",
            ViewMode::Scientific => "Scientifica",
            ViewMode::Programmer => "Programmatore",
        },
        num(w),
        num(h),
        16.0,
        num(match mode {
            ViewMode::Standard => rpn_layout::DISPLAY_WIDTH_STANDARD,
            ViewMode::Scientific => rpn_layout::DISPLAY_WIDTH_SCIENTIFIC,
            // Nel programmatore il display usa la stessa larghezza utile delle altre viste.
            ViewMode::Programmer => rpn_layout::DISPLAY_WIDTH_STANDARD,
        }),
        num(mode.display_base_y()),
        num(mode.display_rows()[0]),
        num(mode.display_rows()[1]),
        num(mode.display_rows()[2]),
        num(mode.display_rows()[3]),
    );

    for (gi, group) in groups.iter().enumerate() {
        if gi > 0 {
            out.push(',');
        }
        let _ = write!(
            out,
            "\n    {{\"name\":\"{}\",\"source\":\"{}\",\"count\":{},\"buttons\":[\n",
            group.name,
            group.source,
            group.buttons.len()
        );
        for (bi, spec) in group.buttons.iter().enumerate() {
            if bi > 0 {
                out.push_str(",\n");
            }
            json_button(spec, bi, out);
        }
        out.push_str("\n    ]}");
    }
    out.push_str("\n  ]}");
}

fn main() {
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "tools/layout/dump.json".to_string());

    let modes = [
        ViewMode::Standard,
        ViewMode::Scientific,
        ViewMode::Programmer,
    ];
    let mut out = String::new();
    out.push_str("{\n");
    out.push_str("  \"source\": \"crates/rpn-layout (dump_layout)\",\n");
    out.push_str("  \"origin\": \"bottom-left\",\n");
    out.push_str("  \"views\": [\n");

    for (vi, mode) in modes.iter().copied().enumerate() {
        if vi > 0 {
            out.push_str(",\n");
        }
        json_view(mode, &mut out);

        // Controllo di coerenza: la somma dei gruppi deve essere, nello stesso ordine,
        // la tavola che le tre UI disegnano davvero.
        let from_groups: Vec<ButtonSpec> = groups_for(mode)
            .into_iter()
            .flat_map(|g| g.buttons)
            .collect();
        let from_table = buttons_for_view(mode);
        assert_eq!(
            from_groups.len(),
            from_table.len(),
            "{}: gruppi {} tasti, buttons_for_view {}",
            mode.as_str(),
            from_groups.len(),
            from_table.len()
        );
        for (i, (a, b)) in from_groups.iter().zip(from_table.iter()).enumerate() {
            assert!(
                a.title == b.title
                    && a.x == b.x
                    && a.y == b.y
                    && a.width == b.width
                    && a.height == b.height,
                "{}: tasto {i} diverge fra gruppi e buttons_for_view ({} vs {})",
                mode.as_str(),
                a.title,
                b.title
            );
        }
        eprintln!(
            "{}: {} tasti in {} gruppi",
            mode.as_str(),
            from_table.len(),
            groups_for(mode).len()
        );
    }

    out.push_str("\n  ]\n}\n");

    if let Some(parent) = std::path::Path::new(&path).parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).expect("creare la cartella di destinazione");
    }
    std::fs::write(&path, &out).expect("scrivere il dump");
    println!("scritto {path} ({} byte)", out.len());
}
