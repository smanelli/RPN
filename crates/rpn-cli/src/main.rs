//! Frontend a riga di comando per la calcolatrice RPN.
//!
//! Vedi DESIGN.md, §5 e decisione D3.

use rpn_core::Engine;
use std::env;
use std::io::{self, BufRead, IsTerminal, Write};
use std::process;

fn print_usage(to_stderr: bool) {
    let text = format!(
        "rpn {}\n\
        Calcolatrice RPN (notazione polacca inversa)\n\n\
        USO:\n    \
            rpn [-s | --stack]\n    \
            rpn <ESPRESSIONE>...\n    \
            rpn -e <ESPRESSIONE>\n    \
            rpn -h | --help\n    \
            rpn -V | --version\n\n\
        MODALITÀ REPL:\n    \
            Senza argomenti (o con --stack), avvia la modalità interattiva su stdin.\n    \
            Nel REPL:\n        \
                u, undo         Annulla l'ultimo passo\n        \
                q, quit, exit   Esce dalla calcolatrice\n        \
                ?               Mostra questo messaggio di aiuto\n\n\
        OPZIONI:\n    \
            -s, --stack     In modalità REPL, stampa l'intero stack dopo ogni riga\n    \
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

fn print_repl_help() {
    println!(
        "Comandi REPL:\n    \
            u, undo         Annulla l'ultimo passo\n    \
            q, quit, exit   Esce dal programma\n    \
            ?               Mostra questo messaggio di aiuto\n\n\
        Operazioni disponibili:\n    \
            + - * /         Operazioni aritmetiche binarie\n    \
            dup             Duplica la cima dello stack\n    \
            swap            Scambia i due elementi in cima allo stack\n    \
            drop            Elimina la cima dello stack\n\n    \
        Formato numerico:\n    \
            norm            Formato standard\n    \
            fix <n>         Formato a virgola fissa con <n> decimali (0-9)\n    \
            sci <n>         Formato scientifico con <n> decimali (0-9)\n    \
            eng <n>         Formato ingegneristico con <n> decimali (0-9)\n    \
            frac <n>        Formato frazionario con denominatore massimo <n> (10, 100, 1000, 10000)"
    );
}

fn run_repl(show_stack: bool) -> i32 {
    let stdin = io::stdin();
    let is_tty = stdin.is_terminal();
    let mut stdout = io::stdout();
    let mut engine = Engine::new();
    let mut input = stdin.lock();
    let mut line = String::new();

    loop {
        if is_tty {
            print!("rpn> ");
            let _ = stdout.flush();
        }

        line.clear();
        match input.read_line(&mut line) {
            Ok(0) => {
                // EOF (Ctrl-D) -> esce con 0
                break;
            }
            Ok(_) => {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }

                if trimmed.eq_ignore_ascii_case("q")
                    || trimmed.eq_ignore_ascii_case("quit")
                    || trimmed.eq_ignore_ascii_case("exit")
                {
                    break;
                }

                if trimmed == "?" {
                    print_repl_help();
                    continue;
                }

                if trimmed.eq_ignore_ascii_case("u")
                    || trimmed.eq_ignore_ascii_case("undo")
                    || trimmed == "\\u"
                {
                    if engine.undo() {
                        if show_stack {
                            let formatted: Vec<String> = engine
                                .stack()
                                .iter()
                                .map(|n| engine.format_value(n))
                                .collect();
                            println!("[{}]", formatted.join(", "));
                        } else if let Some(top) = engine.top() {
                            println!("{}", engine.format_value(&top));
                        }
                    } else {
                        eprintln!("niente da annullare");
                    }
                    continue;
                }

                match engine.eval_line(trimmed) {
                    Ok(_) => {
                        if show_stack {
                            let formatted: Vec<String> = engine
                                .stack()
                                .iter()
                                .map(|n| engine.format_value(n))
                                .collect();
                            println!("[{}]", formatted.join(", "));
                        } else if let Some(top) = engine.top() {
                            println!("{}", engine.format_value(&top));
                        }
                    }
                    Err(err) => {
                        eprintln!("errore: {err}");
                    }
                }
            }
            Err(e) => {
                eprintln!("errore di lettura: {e}");
                return 1;
            }
        }
    }

    0
}

fn main() {
    let args: Vec<String> = env::args().collect();

    // rpn (senza argomenti) -> REPL
    if args.len() == 1 {
        let code = run_repl(false);
        process::exit(code);
    }

    if args[1] == "-h" || args[1] == "--help" {
        print_usage(false);
        process::exit(0);
    }

    if args[1] == "-V" || args[1] == "--version" {
        println!("rpn {}", env!("CARGO_PKG_VERSION"));
        process::exit(0);
    }

    // rpn -s | --stack (senza altri argomenti) -> REPL con visualizzazione dello stack
    if args.len() == 2 && (args[1] == "-s" || args[1] == "--stack") {
        let code = run_repl(true);
        process::exit(code);
    }

    // Se compare --stack o -s insieme ad altri argomenti (es. espressioni one-shot),
    // rifiutiamo con errore d'uso e uscita 2 (scelta esplicita, coerente con -e).
    if args.iter().any(|arg| arg == "-s" || arg == "--stack") {
        eprintln!("errore: l'opzione '--stack' è valida solo in modalità REPL");
        process::exit(2);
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
                println!("{}", engine.format_value(&top));
            }
            process::exit(0);
        }
        Err(err) => {
            eprintln!("errore: {err}");
            process::exit(1);
        }
    }
}
