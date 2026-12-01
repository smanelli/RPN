//! Frontend a riga di comando per la calcolatrice RPN.
//!
//! Vedi DESIGN.md, §5 e decisione D3.

use rpn_core::Engine;
use std::env;
use std::process;

fn print_usage(to_stderr: bool) {
    let text = format!(
        "rpn {}\n\
        Calcolatrice RPN (notazione polacca inversa)\n\n\
        USO:\n    \
            rpn <ESPRESSIONE>...\n    \
            rpn -e <ESPRESSIONE>\n    \
            rpn -h | --help\n    \
            rpn -V | --version\n\n\
        OPZIONI:\n    \
            -e <ESPR>       Valuta l'espressione fornita come stringa\n    \
            -h, --help      Mostra questo messaggio di aiuto\n    \
            -V, --version   Mostra la versione del programma",
        env!("CARGO_PKG_VERSION")
    );
    if to_stderr {
        eprintln!("{text}");
    } else {
        println!("{text}");
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();

    // Nessun argomento (solo il nome del binario) -> messaggio d'uso su stderr, uscita 2
    if args.len() < 2 {
        print_usage(true);
        process::exit(2);
    }

    if args[1] == "-h" || args[1] == "--help" {
        print_usage(false);
        process::exit(0);
    }

    if args[1] == "-V" || args[1] == "--version" {
        println!("rpn {}", env!("CARGO_PKG_VERSION"));
        process::exit(0);
    }

    let expr = if args[1] == "-e" {
        if args.len() == 2 {
            eprintln!("errore: l'opzione '-e' richiede un argomento");
            process::exit(2);
        } else if args.len() > 3 {
            eprintln!("errore: argomenti incompatibili con '-e'");
            process::exit(2);
        } else {
            args[2].clone()
        }
    } else {
        args[1..].join(" ")
    };

    let mut engine = Engine::new();
    match engine.eval_line(&expr) {
        Ok(_) => {
            if let Some(top) = engine.top() {
                println!("{top}");
            }
            process::exit(0);
        }
        Err(err) => {
            eprintln!("errore: {err}");
            process::exit(1);
        }
    }
}
