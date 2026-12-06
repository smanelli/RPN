//! Test di integrazione end-to-end per il binario CLI `rpn`.
//!
//! Vedi DESIGN.md, §5, §7 e decisioni D3, D8, D12, D13.

use std::io::Write;
use std::process::{Command, Stdio};

fn run_rpn(args: &[&str]) -> (Option<i32>, String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_rpn"))
        .args(args)
        .output()
        .expect("esecuzione del binario rpn fallita");

    let stdout = String::from_utf8(output.stdout).expect("stdout non UTF-8");
    let stderr = String::from_utf8(output.stderr).expect("stderr non UTF-8");
    (output.status.code(), stdout, stderr)
}

fn run_rpn_with_stdin(args: &[&str], input: &str) -> (Option<i32>, String, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_rpn"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("esecuzione del binario rpn fallita");

    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(input.as_bytes())
            .expect("scrittura su stdin fallita");
    }

    let output = child
        .wait_with_output()
        .expect("attesa del processo fallita");
    let stdout = String::from_utf8(output.stdout).expect("stdout non UTF-8");
    let stderr = String::from_utf8(output.stderr).expect("stderr non UTF-8");
    (output.status.code(), stdout, stderr)
}

#[test]
fn test_one_shot_positional() {
    let cases: &[(&[&str], &str)] = &[
        (&["3", "4", "+"], "7\n"),
        (&["10", "2", "-"], "8\n"),
        (&["3", "4", "*"], "12\n"),
        (&["12", "4", "/"], "3\n"),
        (&["0.1", "0.2", "+"], "0.30000000000000004\n"),
        (&["5", "dup", "*"], "25\n"),
        (&["3", "4", "swap", "-"], "1\n"),
        (&["3", "4", "drop"], "3\n"),
        (&["-5", "2", "+"], "-3\n"),
    ];

    for (args, expected_stdout) in cases {
        let (code, stdout, stderr) = run_rpn(args);
        assert_eq!(code, Some(0), "Fallito per argomenti {:?}", args);
        assert_eq!(&stdout, expected_stdout, "Stdout errato per {:?}", args);
        assert!(
            stderr.is_empty(),
            "Stderr atteso vuoto per {:?}, trovato: {}",
            args,
            stderr
        );
    }
}

#[test]
fn test_one_shot_flag_e() {
    let cases: &[(&str, &str)] = &[
        ("3 4 + 2 *", "14\n"),
        ("15 7 1 1 + - / 3 * 2 1 1 + + -", "5\n"),
        ("-0.5 1e3 .5", "0.5\n"),
        ("5 DUP *", "25\n"),
    ];

    for (expr, expected_stdout) in cases {
        let (code, stdout, stderr) = run_rpn(&["-e", expr]);
        assert_eq!(code, Some(0), "Fallito per espressione '{}'", expr);
        assert_eq!(&stdout, expected_stdout, "Stdout errato per '{}'", expr);
        assert!(
            stderr.is_empty(),
            "Stderr atteso vuoto per '{}', trovato: {}",
            expr,
            stderr
        );
    }
}

#[test]
fn test_help_flags() {
    for flag in &["-h", "--help"] {
        let (code, stdout, stderr) = run_rpn(&[flag]);
        assert_eq!(code, Some(0));
        assert!(
            stdout.contains("Calcolatrice RPN"),
            "Help non contiene descrizione attesa: {}",
            stdout
        );
        assert!(stdout.contains("USO:"));
        assert!(stderr.is_empty());
    }
}

#[test]
fn test_version_flags() {
    let pkg_version = env!("CARGO_PKG_VERSION");
    for flag in &["-V", "--version"] {
        let (code, stdout, stderr) = run_rpn(&[flag]);
        assert_eq!(code, Some(0));
        assert!(
            stdout.contains(pkg_version),
            "Output versione non contiene {}: {}",
            pkg_version,
            stdout
        );
        assert!(stderr.is_empty());
    }
}

#[test]
fn test_repl_eof_exit_0() {
    // rpn senza argomenti con stdin vuoto termina immediatamente con 0 (EOF)
    let (code1, stdout1, stderr1) = run_rpn(&[]);
    assert_eq!(code1, Some(0));
    assert!(stdout1.is_empty());
    assert!(stderr1.is_empty());

    // Anche via stdin pipe esplicitamente vuoto
    let (code2, stdout2, stderr2) = run_rpn_with_stdin(&[], "");
    assert_eq!(code2, Some(0));
    assert!(stdout2.is_empty());
    assert!(stderr2.is_empty());

    // Con --stack su stdin vuoto
    let (code3, stdout3, stderr3) = run_rpn_with_stdin(&["--stack"], "");
    assert_eq!(code3, Some(0));
    assert!(stdout3.is_empty());
    assert!(stderr3.is_empty());
}

#[test]
fn test_repl_session_accumulating_stack() {
    // Più righe che accumulano valori sullo stack; stampa solo la cima
    let input = "3\n4\n+\n2 *\n";
    let (code, stdout, stderr) = run_rpn_with_stdin(&[], input);
    assert_eq!(code, Some(0));
    assert_eq!(stdout, "3\n4\n7\n14\n");
    assert!(stderr.is_empty());
}

#[test]
fn test_repl_with_stack_flag() {
    // Con --stack, stampa l'intero stack ad ogni riga
    let input = "3\n4\n+\n2 *\n";
    let (code, stdout, stderr) = run_rpn_with_stdin(&["--stack"], input);
    assert_eq!(code, Some(0));
    assert_eq!(stdout, "[3]\n[3, 4]\n[7]\n[14]\n");
    assert!(stderr.is_empty());

    // Stesso comportamento con il flag breve -s
    let (code_s, stdout_s, stderr_s) = run_rpn_with_stdin(&["-s"], input);
    assert_eq!(code_s, Some(0));
    assert_eq!(stdout_s, "[3]\n[3, 4]\n[7]\n[14]\n");
    assert!(stderr_s.is_empty());

    // Se lo stack viene svuotato, stampa []
    let input_empty = "10\ndrop\n";
    let (code_e, stdout_e, stderr_e) = run_rpn_with_stdin(&["--stack"], input_empty);
    assert_eq!(code_e, Some(0));
    assert_eq!(stdout_e, "[10]\n[]\n");
    assert!(stderr_e.is_empty());
}

#[test]
fn test_repl_error_does_not_abort_session() {
    // Una riga errata stampa l'errore su stderr senza interrompere il REPL
    let input = "1 0 /\n5 5 +\n";
    let (code, stdout, stderr) = run_rpn_with_stdin(&[], input);
    assert_eq!(code, Some(0));
    assert_eq!(stdout, "10\n");
    assert!(
        stderr.contains("divisione per zero"),
        "Stderr atteso contenente l'errore, trovato: {}",
        stderr
    );
}

#[test]
fn test_repl_quit_commands() {
    for cmd in &["q", "quit", "exit", "Q", "QUIT", "EXIT"] {
        let input = format!("5\n{cmd}\n10\n");
        let (code, stdout, stderr) = run_rpn_with_stdin(&[], &input);
        assert_eq!(code, Some(0), "Fallito per comando di uscita '{cmd}'");
        assert_eq!(
            stdout, "5\n",
            "La riga dopo '{cmd}' non doveva essere eseguita"
        );
        assert!(stderr.is_empty());
    }
}

#[test]
fn test_repl_empty_lines_and_help() {
    let input = "  \n\t\n?\n42\n";
    let (code, stdout, stderr) = run_rpn_with_stdin(&[], input);
    assert_eq!(code, Some(0));
    assert!(
        stdout.contains("Comandi REPL"),
        "Aiuto non trovato in stdout: {}",
        stdout
    );
    assert!(
        stdout.ends_with("42\n"),
        "L'espressione dopo '?' deve essere valutata"
    );
    assert!(stderr.is_empty());
}

#[test]
fn test_stack_flag_incompatible_with_one_shot_exit_2() {
    let cases: &[&[&str]] = &[
        &["--stack", "3", "4", "+"],
        &["-s", "3", "4", "+"],
        &["-e", "3 4 +", "--stack"],
        &["--stack", "-e", "3 4 +"],
        &["-s", "-s"],
    ];

    for args in cases {
        let (code, stdout, stderr) = run_rpn(args);
        assert_eq!(code, Some(2), "Fallito per argomenti {:?}", args);
        assert!(stdout.is_empty());
        assert!(
            stderr.contains("l'opzione '--stack' è valida solo in modalità REPL"),
            "Messaggio d'errore errato per {:?}: {}",
            args,
            stderr
        );
    }
}

#[test]
fn test_cli_non_finite_tokens_rejected_d12() {
    let bad_tokens = ["inf", "-inf", "nan", "infinity", "INF", "+inf", "1e999"];
    for token in bad_tokens {
        let (code, stdout, stderr) = run_rpn(&["-e", token]);
        assert_eq!(code, Some(1), "Token non finito '{}' doveva fallire", token);
        assert!(stdout.is_empty());
        assert!(
            stderr.contains("numero non valido"),
            "Stderr per '{}' doveva contenere 'numero non valido': {}",
            token,
            stderr
        );
    }

    // Risultati non finiti prodotti dal calcolo sono invece consentiti
    let (code_inf, stdout_inf, stderr_inf) = run_rpn(&["-e", "1e308 1e308 *"]);
    assert_eq!(code_inf, Some(0));
    assert_eq!(stdout_inf, "inf\n");
    assert!(stderr_inf.is_empty());
}

#[test]
fn test_invalid_usage_flag_e_exit_2() {
    // Solo -e senza espressione
    let (code1, stdout1, stderr1) = run_rpn(&["-e"]);
    assert_eq!(code1, Some(2));
    assert!(stdout1.is_empty());
    assert!(stderr1.contains("richiede un argomento"));

    // -e con argomenti multipli incompatibili
    let (code2, stdout2, stderr2) = run_rpn(&["-e", "3 4 +", "extra"]);
    assert_eq!(code2, Some(2));
    assert!(stdout2.is_empty());
    assert!(stderr2.contains("incompatibili"));
}

#[test]
fn test_eval_errors_exit_1() {
    let error_cases: &[(&[&str], &str)] = &[
        // Divisione per zero
        (&["3", "0", "/"], "divisione per zero"),
        (&["0", "0", "/"], "divisione per zero"),
        (&["-e", "10 0 /"], "divisione per zero"),
        // Underflow
        (&["+"], "stack insufficiente"),
        (&["1", "+"], "stack insufficiente"),
        (&["dup"], "stack insufficiente"),
        (&["drop"], "stack insufficiente"),
        (&["1", "swap"], "stack insufficiente"),
        // Token sconosciuto
        (&["foo"], "token sconosciuto"),
        (&["baz"], "token sconosciuto"),
        (&["-e", "1 2 + bar"], "token sconosciuto"),
        // Numero non valido
        (&["1,5"], "numero non valido"),
        (&["3..2"], "numero non valido"),
        (&["-e", "4 ,5 +"], "numero non valido"),
        // Operazione riservata agli interi (NotInteger)
        (&["-e", "1.5 not"], "operazione riservata agli interi"),
        (&["-e", "1.5 2 and"], "operazione riservata agli interi"),
        (&["-e", "1.5 bswap"], "operazione riservata agli interi"),
    ];

    for (args, expected_err_substring) in error_cases {
        let (code, stdout, stderr) = run_rpn(args);
        assert_eq!(code, Some(1), "Exit code errato per {:?}", args);
        assert!(
            stdout.is_empty(),
            "Stdout deve essere VUOTO in caso di errore di valutazione per {:?}, invece era: {:?}",
            args,
            stdout
        );
        assert!(
            stderr.contains(expected_err_substring),
            "Stderr per {:?} non contiene '{}': {}",
            args,
            expected_err_substring,
            stderr
        );
    }
}

#[test]
fn test_empty_stack_output() {
    // Espressione vuota non stampa nulla ed esce 0
    let (code1, stdout1, stderr1) = run_rpn(&["-e", ""]);
    assert_eq!(code1, Some(0));
    assert!(stdout1.is_empty());
    assert!(stderr1.is_empty());

    // Drop che svuota lo stack
    let (code2, stdout2, stderr2) = run_rpn(&["42", "drop"]);
    assert_eq!(code2, Some(0));
    assert!(stdout2.is_empty());
    assert!(stderr2.is_empty());

    // D13: rpn -e "3 drop" esce con 0 e non stampa nulla su stdout
    let (code3, stdout3, stderr3) = run_rpn(&["-e", "3 drop"]);
    assert_eq!(code3, Some(0));
    assert!(
        stdout3.is_empty(),
        "Stdout deve essere vuoto per -e '3 drop'"
    );
    assert!(
        stderr3.is_empty(),
        "Stderr deve essere vuoto per -e '3 drop'"
    );
}

#[test]
fn test_repl_undo_command() {
    // Normal REPL: u annulla e stampa la nuova cima dello stack
    let input = "10 20 +\nu\n";
    let (code, stdout, stderr) = run_rpn_with_stdin(&[], input);
    assert_eq!(code, Some(0));
    assert_eq!(stdout, "30\n20\n");
    assert!(stderr.is_empty());

    // REPL con --stack: u annulla e mostra l'intero stack ad ogni passo
    let input_stack = "1 2 3 + +\nu\nu\nu\n";
    let (code_s, stdout_s, stderr_s) = run_rpn_with_stdin(&["--stack"], input_stack);
    assert_eq!(code_s, Some(0));
    assert_eq!(stdout_s, "[6]\n[1, 5]\n[1, 2, 3]\n[1, 2]\n");
    assert!(stderr_s.is_empty());
}

#[test]
fn test_repl_undo_clear() {
    let input = "1 2 clear\nu\n";
    let (code, stdout, stderr) = run_rpn_with_stdin(&["--stack"], input);
    assert_eq!(code, Some(0));
    assert_eq!(stdout, "[]\n[1, 2]\n");
    assert!(stderr.is_empty());
}

#[test]
fn test_repl_undo_empty_history_writes_stderr_and_continues() {
    // u su storia vuota scrive su stderr ("niente da annullare") e NON chiude la sessione
    let input = "u\n5 5 +\n";
    let (code, stdout, stderr) = run_rpn_with_stdin(&[], input);
    assert_eq!(code, Some(0));
    assert_eq!(stdout, "10\n");
    assert_eq!(stderr, "niente da annullare\n");
}

#[test]
fn test_repl_undo_full_word_case_insensitive() {
    // undo come parola intera, anche maiuscola
    let input = "10 20 +\nundo\n";
    let (code, stdout, stderr) = run_rpn_with_stdin(&[], input);
    assert_eq!(code, Some(0));
    assert_eq!(stdout, "30\n20\n");
    assert!(stderr.is_empty());

    let input_upper = "7 8 *\nUNDO\n";
    let (code_u, stdout_u, stderr_u) = run_rpn_with_stdin(&["--stack"], input_upper);
    assert_eq!(code_u, Some(0));
    assert_eq!(stdout_u, "[56]\n[7, 8]\n");
    assert!(stderr_u.is_empty());
}

#[test]
fn test_help_and_repl_help_contain_undo() {
    // -h deve contenere "u, undo"
    let (code_h, stdout_h, stderr_h) = run_rpn(&["-h"]);
    assert_eq!(code_h, Some(0));
    assert!(stdout_h.contains("u, undo"));
    assert!(stderr_h.is_empty());

    // ? in REPL deve contenere "u, undo"
    let (code_q, stdout_q, stderr_q) = run_rpn_with_stdin(&[], "?\n");
    assert_eq!(code_q, Some(0));
    assert!(stdout_q.contains("u, undo"));
    assert!(stderr_q.is_empty());
}

#[test]
fn test_cli_bitwise_operations() {
    let cases: &[(&str, &str)] = &[
        ("int 12 10 and", "8\n"),
        ("int 12 10 or", "14\n"),
        ("int 12 10 xor", "6\n"),
        ("int 0 not", "-1\n"),
        ("int 1 4 shl", "16\n"),
        ("int 1 63 shl", "-9223372036854775808\n"),
        ("int 1 64 shl", "0\n"),
        ("int -16 2 shr", "-4\n"),
        ("int 1 63 rol hex", "8000000000000000\n"),
        ("hex int 1 63 rol", "800000000\n"),
        ("int 72623859790382856 bswap hex", "807060504030201\n"),
        ("hex 0102030405060708 bswap", "807060504030201\n"),
    ];

    for (expr, expected_stdout) in cases {
        let (code, stdout, stderr) = run_rpn(&["-e", expr]);
        assert_eq!(code, Some(0), "Fallito per espressione '{}'", expr);
        assert_eq!(&stdout, expected_stdout, "Stdout errato per '{}'", expr);
        assert!(
            stderr.is_empty(),
            "Stderr atteso vuoto per '{}', trovato: {}",
            expr,
            stderr
        );
    }

    // not su un reale dà NotInteger
    let (code_not, stdout_not, stderr_not) = run_rpn(&["-e", "1.5 not"]);
    assert_eq!(code_not, Some(1));
    assert!(stdout_not.is_empty());
    assert!(stderr_not.contains("operazione riservata agli interi: 'NOT'"));

    // Invocazioni prefisse not 1.5 e int not 0 trovano lo stack vuoto (underflow)
    let (code_p1, stdout_p1, stderr_p1) = run_rpn(&["-e", "not 1.5"]);
    assert_eq!(code_p1, Some(1));
    assert!(stdout_p1.is_empty());
    assert!(stderr_p1.contains("stack insufficiente per 'NOT': richiesti 1, presenti 0"));

    let (code_p2, stdout_p2, stderr_p2) = run_rpn(&["-e", "int not 0"]);
    assert_eq!(code_p2, Some(1));
    assert!(stdout_p2.is_empty());
    assert!(stderr_p2.contains("stack insufficiente per 'NOT': richiesti 1, presenti 0"));
}

#[test]
fn test_cli_hp_stack_semantics() {
    let cases: &[(&str, &str)] = &[
        ("5 enter +", "10\n"),
        ("5 enter enter", "5\n"),
        ("2 enter 3 +", "5\n"),
        ("5 enter 7", "7\n"),
        ("5 clx 7", "7\n"),
        ("2 sqrt lastx", "2\n"),
        ("2 3 + lastx", "3\n"),
        ("2 enter 3 + lastx", "3\n"),
        ("2 sqrt clx lastx", "2\n"),
        ("2 3 swap lastx", "0\n"),
        ("enter", "0\n"),
        ("5 dup", "5\n"),
        ("5 dup *", "25\n"),
    ];

    for (expr, expected_stdout) in cases {
        let (code, stdout, stderr) = run_rpn(&["-e", expr]);
        assert_eq!(code, Some(0), "Fallito con -e per '{}'", expr);
        assert_eq!(&stdout, expected_stdout, "Stdout errato per '{}'", expr);
        assert!(
            stderr.is_empty(),
            "Stderr atteso vuoto per '{}', trovato: {}",
            expr,
            stderr
        );

        // Anche come argomenti posizionali
        let tokens: Vec<&str> = expr.split_whitespace().collect();
        let (code_pos, stdout_pos, stderr_pos) = run_rpn(&tokens);
        assert_eq!(code_pos, Some(0), "Fallito posizionale per '{:?}'", tokens);
        assert_eq!(
            &stdout_pos, expected_stdout,
            "Stdout posizionale errato per '{:?}'",
            tokens
        );
        assert!(stderr_pos.is_empty());
    }
}

#[test]
fn test_cli_hp_stack_with_stack_flag() {
    // 5 enter enter -> tre livelli uguali a 5
    let (code, stdout, stderr) = run_rpn_with_stdin(&["--stack"], "5 enter enter\n");
    assert_eq!(code, Some(0));
    assert_eq!(stdout, "[5, 5, 5]\n");
    assert!(stderr.is_empty());

    // 5 enter 7 -> Y = 5, X = 7 (7 sostituisce la cima duplicata da enter)
    let (code2, stdout2, stderr2) = run_rpn_with_stdin(&["--stack"], "5 enter 7\n");
    assert_eq!(code2, Some(0));
    assert_eq!(stdout2, "[5, 7]\n");
    assert!(stderr2.is_empty());

    // 5 clx 7 -> un solo livello: 7 (CLX non lascia il suo 0 sotto)
    let (code3, stdout3, stderr3) = run_rpn_with_stdin(&["--stack"], "5 clx 7\n");
    assert_eq!(code3, Some(0));
    assert_eq!(stdout3, "[7]\n");
    assert!(stderr3.is_empty());

    // enter su stack vuoto -> due livelli a 0
    let (code4, stdout4, stderr4) = run_rpn_with_stdin(&["--stack"], "enter\n");
    assert_eq!(code4, Some(0));
    assert_eq!(stdout4, "[0, 0]\n");
    assert!(stderr4.is_empty());

    // 5 dup resta disponibile e produce due livelli a 5
    let (code5, stdout5, stderr5) = run_rpn_with_stdin(&["--stack"], "5 dup\n");
    assert_eq!(code5, Some(0));
    assert_eq!(stdout5, "[5, 5]\n");
    assert!(stderr5.is_empty());
}

#[test]
fn test_cli_hp_undo_in_repl() {
    // Dopo 5 enter, undo ripristina lo stato precedente e lift_enabled = true;
    // quindi 7 successivo viene impilato ([5, 7]) anziché sovrascrivere [7].
    let input_enter = "5\nenter\nu\n7\n";
    let (code1, stdout1, stderr1) = run_rpn_with_stdin(&["--stack"], input_enter);
    assert_eq!(code1, Some(0));
    assert_eq!(stdout1, "[5]\n[5, 5]\n[5]\n[5, 7]\n");
    assert!(stderr1.is_empty());

    // Dopo 5 clx, undo ripristina lo stack [5] e lift_enabled = true;
    // quindi 7 successivo viene impilato ([5, 7]).
    let input_clx = "5\nclx\nu\n7\n";
    let (code2, stdout2, stderr2) = run_rpn_with_stdin(&["--stack"], input_clx);
    assert_eq!(code2, Some(0));
    assert_eq!(stdout2, "[5]\n[0]\n[5]\n[5, 7]\n");
    assert!(stderr2.is_empty());

    // Dopo 5 enter 7, undo ripristina [5, 5] con lift_enabled = false;
    // il successivo 8 sovrascrive la cima duplicata -> [5, 8].
    let input_replace = "5 enter 7\nu\n8\n";
    let (code3, stdout3, stderr3) = run_rpn_with_stdin(&["--stack"], input_replace);
    assert_eq!(code3, Some(0));
    assert_eq!(stdout3, "[5, 7]\n[5, 5]\n[5, 8]\n");
    assert!(stderr3.is_empty());
}

#[test]
fn test_cli_lift_and_stack_depth_after_operations() {
    // 1. 5 enter swap 3 -> [5, 5, 3] (swap riabilita, 3 impila)
    let (code1, stdout1, stderr1) = run_rpn_with_stdin(&["--stack"], "5 enter swap 3\n");
    assert_eq!(code1, Some(0));
    assert_eq!(stdout1, "[5, 5, 3]\n");
    assert!(stderr1.is_empty());

    let (c1_step, out1_step, err1_step) = run_rpn_with_stdin(&["--stack"], "5\nenter\nswap\n3\n");
    assert_eq!(c1_step, Some(0));
    assert_eq!(out1_step, "[5]\n[5, 5]\n[5, 5]\n[5, 5, 3]\n");
    assert!(err1_step.is_empty());

    // 2. 5 enter drop 3 -> [5, 3] (drop toglie la cima e riabilita)
    let (code2, stdout2, stderr2) = run_rpn_with_stdin(&["--stack"], "5 enter drop 3\n");
    assert_eq!(code2, Some(0));
    assert_eq!(stdout2, "[5, 3]\n");
    assert!(stderr2.is_empty());

    let (c2_step, out2_step, err2_step) = run_rpn_with_stdin(&["--stack"], "5\nenter\ndrop\n3\n");
    assert_eq!(c2_step, Some(0));
    assert_eq!(out2_step, "[5]\n[5, 5]\n[5]\n[5, 3]\n");
    assert!(err2_step.is_empty());

    // 3a. 5 clx 3 -> [3] (clx azzera e disabilita: il 3 scrive sopra)
    let (code3a, stdout3a, stderr3a) = run_rpn_with_stdin(&["--stack"], "5 clx 3\n");
    assert_eq!(code3a, Some(0));
    assert_eq!(stdout3a, "[3]\n");
    assert!(stderr3a.is_empty());

    let (c3a_step, out3a_step, err3a_step) = run_rpn_with_stdin(&["--stack"], "5\nclx\n3\n");
    assert_eq!(c3a_step, Some(0));
    assert_eq!(out3a_step, "[5]\n[0]\n[3]\n");
    assert!(err3a_step.is_empty());

    // 3b. 5 enter clx 3 -> [5, 3] (enter [5, 5], clx azzera cima [5, 0], 3 scrive sopra [5, 3])
    let (code3b, stdout3b, stderr3b) = run_rpn_with_stdin(&["--stack"], "5 enter clx 3\n");
    assert_eq!(code3b, Some(0));
    assert_eq!(stdout3b, "[5, 3]\n");
    assert!(stderr3b.is_empty());

    // 4. 5 enter 3 -> [5, 3] (enter disabilita: il 3 scrive sopra la cima)
    let (code4, stdout4, stderr4) = run_rpn_with_stdin(&["--stack"], "5 enter 3\n");
    assert_eq!(code4, Some(0));
    assert_eq!(stdout4, "[5, 3]\n");
    assert!(stderr4.is_empty());

    let (c4_step, out4_step, err4_step) = run_rpn_with_stdin(&["--stack"], "5\nenter\n3\n");
    assert_eq!(c4_step, Some(0));
    assert_eq!(out4_step, "[5]\n[5, 5]\n[5, 3]\n");
    assert!(err4_step.is_empty());

    // 5. 2 3 + 7 -> [5, 7] (l'operazione + riabilita, 7 impila)
    let (code5, stdout5, stderr5) = run_rpn_with_stdin(&["--stack"], "2 3 + 7\n");
    assert_eq!(code5, Some(0));
    assert_eq!(stdout5, "[5, 7]\n");
    assert!(stderr5.is_empty());

    // 6. 1 2 3 4 5 6 7 8 9 10 -> dieci livelli, dopo swap cima 9 e sottocima 10 (stack infinito)
    let (code6, stdout6, stderr6) = run_rpn_with_stdin(&["--stack"], "1 2 3 4 5 6 7 8 9 10 swap\n");
    assert_eq!(code6, Some(0));
    assert_eq!(stdout6, "[1, 2, 3, 4, 5, 6, 7, 8, 10, 9]\n");
    assert!(stderr6.is_empty());
}

#[test]
fn test_cli_inverse_hyperbolics() {
    let (code, stdout, stderr) = run_rpn(&["-e", "0 asinh"]);
    assert_eq!(code, Some(0));
    assert_eq!(stdout, "0\n");
    assert!(stderr.is_empty());

    let (code, stdout, stderr) = run_rpn(&["-e", "1 acosh"]);
    assert_eq!(code, Some(0));
    assert_eq!(stdout, "0\n");
    assert!(stderr.is_empty());

    let (code, stdout, stderr) = run_rpn(&["-e", "0 atanh"]);
    assert_eq!(code, Some(0));
    assert_eq!(stdout, "0\n");
    assert!(stderr.is_empty());

    // Dominio IEEE: 0.5 acosh produce NaN, 2 atanh produce NaN
    let (code, stdout, stderr) = run_rpn(&["-e", "0.5 acosh"]);
    assert_eq!(code, Some(0));
    assert_eq!(stdout, "NaN\n");
    assert!(stderr.is_empty());

    let (code, stdout, stderr) = run_rpn(&["-e", "2 atanh"]);
    assert_eq!(code, Some(0));
    assert_eq!(stdout, "NaN\n");
    assert!(stderr.is_empty());
}

#[test]
fn test_cli_phase_8q_operations() {
    // 1. Operazioni esatte con flag -e
    let cases: &[(&str, &str)] = &[
        ("5 2 ncr", "10\n"),
        ("5 2 npr", "20\n"),
        ("7 3 mod", "1\n"),
        ("-7 3 mod", "2\n"),
        ("50 200 dpct", "300\n"),
        ("200 50 dpct", "-75\n"),
    ];

    for (expr, expected) in cases {
        let (code, stdout, stderr) = run_rpn(&["-e", expr]);
        assert_eq!(code, Some(0), "Fallito per -e {}", expr);
        assert_eq!(stdout, *expected, "Stdout errato per -e {}", expr);
        assert!(stderr.is_empty(), "Stderr non vuoto per -e {}", expr);
    }

    // 2. Argomenti posizionali
    let (code, stdout, stderr) = run_rpn(&["5", "2", "ncr"]);
    assert_eq!(code, Some(0));
    assert_eq!(stdout, "10\n");
    assert!(stderr.is_empty());

    let (code, stdout, stderr) = run_rpn(&["-7", "3", "mod"]);
    assert_eq!(code, Some(0));
    assert_eq!(stdout, "2\n");
    assert!(stderr.is_empty());

    let (code, stdout, stderr) = run_rpn(&["50", "200", "dpct"]);
    assert_eq!(code, Some(0));
    assert_eq!(stdout, "300\n");
    assert!(stderr.is_empty());

    // 3. Errori (exit code 1 con messaggio appropriato su stderr)
    let (code, stdout, stderr) = run_rpn(&["-e", "5 7 ncr"]);
    assert_eq!(code, Some(1));
    assert!(stdout.is_empty());
    assert!(
        stderr.contains("errore di dominio"),
        "Atteso 'errore di dominio', trovato: {stderr}"
    );

    let (code, stdout, stderr) = run_rpn(&["-e", "5 0 mod"]);
    assert_eq!(code, Some(1));
    assert!(stdout.is_empty());
    assert!(
        stderr.contains("divisione per zero"),
        "Atteso 'divisione per zero', trovato: {stderr}"
    );

    let (code, stdout, stderr) = run_rpn(&["-e", "1.5 2 mod"]);
    assert_eq!(code, Some(1));
    assert!(stdout.is_empty());
    assert!(
        stderr.contains("operazione riservata agli interi"),
        "Atteso 'operazione riservata agli interi', trovato: {stderr}"
    );

    // 4. Traboccamento in CLI
    let (code, stdout, stderr) = run_rpn(&["-e", "21 21 npr"]);
    assert_eq!(code, Some(0));
    assert!(
        stdout.starts_with("51090942171709440000"),
        "Traboccamento atteso in virgola mobile, trovato: {stdout}"
    );
    assert!(stderr.is_empty());

    // 5. REPL con lastx e undo
    let (code, stdout, stderr) = run_rpn_with_stdin(&["--stack"], "5 2 ncr\nlastx\nu\nu\n");
    assert_eq!(code, Some(0));
    assert_eq!(stdout, "[10]\n[10, 2]\n[10]\n[5, 2]\n");
    assert!(stderr.is_empty());
}

#[test]
fn test_cli_phase_8r_grad_and_register_arithmetic() {
    // 1. Gradi centesimali con -e e posizionali
    let (code, stdout, stderr) = run_rpn(&["-e", "grad 100 sin"]);
    assert_eq!(code, Some(0));
    assert_eq!(stdout, "1\n");
    assert!(stderr.is_empty());

    let (code, stdout, stderr) = run_rpn(&["grad", "100", "sin"]);
    assert_eq!(code, Some(0));
    assert_eq!(stdout, "1\n");
    assert!(stderr.is_empty());

    let (code, stdout, stderr) = run_rpn(&["-e", "grad 50 sin"]);
    assert_eq!(code, Some(0));
    assert_eq!(stdout, "0.7071067811865476\n");
    assert!(stderr.is_empty());

    let (code, stdout, stderr) = run_rpn(&["-e", "deg 90 sin"]);
    assert_eq!(code, Some(0));
    assert_eq!(stdout, "1\n");
    assert!(stderr.is_empty());

    // 2. Aritmetica sui registri (sto+, sto-, sto*, sto/)
    let cases: &[(&str, &str)] = &[
        ("10 sto 0 5 sto+ 0 rcl 0", "15\n"),
        ("10 sto 0 3 sto- 0 rcl 0", "7\n"),
        ("10 sto 0 4 sto* 0 rcl 0", "40\n"),
        ("20 sto 0 4 sto/ 0 rcl 0", "5\n"),
    ];
    for (expr, expected) in cases {
        let (code, stdout, stderr) = run_rpn(&["-e", expr]);
        assert_eq!(code, Some(0), "Fallito per -e {}", expr);
        assert_eq!(stdout, *expected, "Stdout errato per -e {}", expr);
        assert!(stderr.is_empty());
    }

    // Posizionali per aritmetica registri
    let (code, stdout, stderr) = run_rpn(&["10", "sto", "1", "5", "sto+", "1", "rcl", "1"]);
    assert_eq!(code, Some(0));
    assert_eq!(stdout, "15\n");
    assert!(stderr.is_empty());

    // 3. Modo intero: avvolgimento e divisione troncata
    let (code, stdout, stderr) = run_rpn(&["-e", "int 9223372036854775807 sto 0 1 sto+ 0 rcl 0"]);
    assert_eq!(code, Some(0));
    assert_eq!(stdout, "-9223372036854775808\n");
    assert!(stderr.is_empty());

    let (code, stdout, stderr) = run_rpn(&["-e", "int 7 sto 0 2 sto/ 0 rcl 0"]);
    assert_eq!(code, Some(0));
    assert_eq!(stdout, "3\n");
    assert!(stderr.is_empty());

    let (code, stdout, stderr) = run_rpn(&["-e", "int -7 sto 0 2 sto/ 0 rcl 0"]);
    assert_eq!(code, Some(0));
    assert_eq!(stdout, "-3\n");
    assert!(stderr.is_empty());

    // 4. Errori: divisione per zero e bad register
    let (code, stdout, stderr) = run_rpn(&["-e", "10 sto 0 0 sto/ 0"]);
    assert_eq!(code, Some(1));
    assert!(stdout.is_empty());
    assert!(
        stderr.contains("divisione per zero"),
        "Atteso 'divisione per zero', trovato: {stderr}"
    );

    let (code, stdout, stderr) = run_rpn(&["-e", "5 sto+ 10"]);
    assert_eq!(code, Some(1));
    assert!(stdout.is_empty());
    assert!(
        stderr.contains("registro non valido"),
        "Atteso 'registro non valido', trovato: {stderr}"
    );

    // 5. REPL con stack e verifica non-consumo di X e undo
    // 10 sto 0: stack [10], reg 0 = 10
    // 5 sto+ 0: stack [10, 5], reg 0 = 15
    // u: annulla sto+ 0 -> stack resta [10, 5], reg 0 torna a 10
    // rcl 0: impila reg 0 -> stack [10, 5, 10]
    let (code, stdout, stderr) = run_rpn_with_stdin(&["--stack"], "10 sto 0\n5 sto+ 0\nu\nrcl 0\n");
    assert_eq!(code, Some(0));
    assert_eq!(stdout, "[10]\n[10, 5]\n[10, 5]\n[10, 5, 10]\n");
    assert!(stderr.is_empty());
}

#[test]
fn test_cli_phase_8s_display_formats() {
    // 1. Norm: comportamento identico a prima (default)
    let (c, out, err) = run_rpn(&["-e", "1 3 /"]);
    assert_eq!(c, Some(0));
    assert_eq!(out, "0.3333333333333333\n");
    assert!(err.is_empty());

    let (c, out, err) = run_rpn(&["-e", "12345.678"]);
    assert_eq!(c, Some(0));
    assert_eq!(out, "12345.678\n");
    assert!(err.is_empty());

    let (c, out, err) = run_rpn(&["-e", "0.000123"]);
    assert_eq!(c, Some(0));
    assert_eq!(out, "0.000123\n");
    assert!(err.is_empty());

    let (c, out, err) = run_rpn(&["-e", "1e20"]);
    assert_eq!(c, Some(0));
    assert_eq!(out, "100000000000000000000\n");
    assert!(err.is_empty());

    // 2. Fix 2
    let (c, out, _) = run_rpn(&["-e", "1 3 / fix 2"]);
    assert_eq!(c, Some(0));
    assert_eq!(out, "0.33\n");

    let (c, out, _) = run_rpn(&["-e", "12345.678 fix 2"]);
    assert_eq!(c, Some(0));
    assert_eq!(out, "12345.68\n");

    let (c, out, _) = run_rpn(&["-e", "0.000123 fix 2"]);
    assert_eq!(c, Some(0));
    assert_eq!(out, "0.00\n");

    let (c, out, _) = run_rpn(&["-e", "1e20 fix 2"]);
    assert_eq!(c, Some(0));
    assert_eq!(out, "100000000000000000000\n"); // ripiega su Norm perché >= 1e12

    // 3. Sci 2
    let (c, out, _) = run_rpn(&["-e", "1 3 / sci 2"]);
    assert_eq!(c, Some(0));
    assert_eq!(out, "3.33e-1\n");

    let (c, out, _) = run_rpn(&["-e", "12345.678 sci 2"]);
    assert_eq!(c, Some(0));
    assert_eq!(out, "1.23e4\n");

    let (c, out, _) = run_rpn(&["-e", "0.000123 sci 2"]);
    assert_eq!(c, Some(0));
    assert_eq!(out, "1.23e-4\n");

    let (c, out, _) = run_rpn(&["-e", "1e20 sci 2"]);
    assert_eq!(c, Some(0));
    assert_eq!(out, "1.00e20\n");

    // 4. Eng 2
    let (c, out, _) = run_rpn(&["-e", "1 3 / eng 2"]);
    assert_eq!(c, Some(0));
    assert_eq!(out, "333.33e-3\n");

    let (c, out, _) = run_rpn(&["-e", "12345.678 eng 2"]);
    assert_eq!(c, Some(0));
    assert_eq!(out, "12.35e3\n");

    let (c, out, _) = run_rpn(&["-e", "0.000123 eng 2"]);
    assert_eq!(c, Some(0));
    assert_eq!(out, "123.00e-6\n");

    let (c, out, _) = run_rpn(&["-e", "1e20 eng 2"]);
    assert_eq!(c, Some(0));
    assert_eq!(out, "100.00e18\n");

    // 5. Errori d'uso: fuori scala o argomenti mancanti
    let (c, out, err) = run_rpn(&["-e", "fix 10"]);
    assert_eq!(c, Some(1));
    assert!(out.is_empty());
    assert!(
        err.contains("decimali non validi: 'fix 10'"),
        "Atteso 'decimali non validi: 'fix 10'', ottenuto: {err}"
    );

    let (c, out, err) = run_rpn(&["-e", "fix"]);
    assert_eq!(c, Some(1));
    assert!(out.is_empty());
    assert!(
        err.contains("decimali non validi: 'fix'"),
        "Atteso 'decimali non validi: 'fix'', ottenuto: {err}"
    );

    let (c, out, err) = run_rpn(&["-e", "sci -1"]);
    assert_eq!(c, Some(1));
    assert!(out.is_empty());
    assert!(
        err.contains("decimali non validi: 'sci -1'"),
        "Atteso 'decimali non validi: 'sci -1'', ottenuto: {err}"
    );

    let (c, out, err) = run_rpn(&["-e", "eng abc"]);
    assert_eq!(c, Some(1));
    assert!(out.is_empty());
    assert!(
        err.contains("decimali non validi: 'eng abc'"),
        "Atteso 'decimali non validi: 'eng abc'', ottenuto: {err}"
    );

    // 6. REPL con cambio di formato e undo
    let (code, stdout, stderr) =
        run_rpn_with_stdin(&["--stack"], "1 3 /\nfix 2\nsci 3\neng 2\nnorm\nu\n");
    assert_eq!(code, Some(0));
    assert_eq!(
        stdout,
        "[0.3333333333333333]\n[0.33]\n[3.333e-1]\n[333.33e-3]\n[0.3333333333333333]\n[1, 3]\n"
    );
    assert!(stderr.is_empty());
}

#[test]
fn test_cli_phase_8t_hms_and_h() {
    // 1. Posizionale e flag -e
    let (c, out, err) = run_rpn(&["1.5", "hms"]);
    assert_eq!(c, Some(0));
    assert_eq!(out, "1.3\n");
    assert!(err.is_empty());

    let (c, out, err) = run_rpn(&["-e", "1.5 hms"]);
    assert_eq!(c, Some(0));
    assert_eq!(out, "1.3\n");
    assert!(err.is_empty());

    let (c, out, err) = run_rpn(&["1.30", "h"]);
    assert_eq!(c, Some(0));
    assert_eq!(out, "1.5\n");
    assert!(err.is_empty());

    let (c, out, err) = run_rpn(&["-e", "1.30 h"]);
    assert_eq!(c, Some(0));
    assert_eq!(out, "1.5\n");
    assert!(err.is_empty());

    // 2. Valori con decimali e formato fix 2
    let (c, out, err) = run_rpn(&["-e", "1.5 hms fix 2"]);
    assert_eq!(c, Some(0));
    assert_eq!(out, "1.30\n");
    assert!(err.is_empty());

    let (c, out, err) = run_rpn(&["-e", "1.75 hms fix 2"]);
    assert_eq!(c, Some(0));
    assert_eq!(out, "1.45\n");
    assert!(err.is_empty());

    let (c, out, err) = run_rpn(&["-e", "1.45 h"]);
    assert_eq!(c, Some(0));
    assert_eq!(out, "1.75\n");
    assert!(err.is_empty());

    // 3. Negativi e riporti
    let (c, out, err) = run_rpn(&["-e", "-1.5 hms fix 2"]);
    assert_eq!(c, Some(0));
    assert_eq!(out, "-1.30\n");
    assert!(err.is_empty());

    let (c, out, err) = run_rpn(&["-e", "-1.30 h"]);
    assert_eq!(c, Some(0));
    assert_eq!(out, "-1.5\n");
    assert!(err.is_empty());

    let (c, out, err) = run_rpn(&["-e", "1.5960 h"]);
    assert_eq!(c, Some(0));
    assert_eq!(out, "2\n");
    assert!(err.is_empty());

    let (c, out, err) = run_rpn(&["-e", "1.99999999999999 hms"]);
    assert_eq!(c, Some(0));
    assert_eq!(out, "2\n");
    assert!(err.is_empty());

    // 4. Case-insensitivity
    let (c, out, err) = run_rpn(&["-e", "1.5 HMS fix 2"]);
    assert_eq!(c, Some(0));
    assert_eq!(out, "1.30\n");
    assert!(err.is_empty());

    let (c, out, err) = run_rpn(&["-e", "1.30 H"]);
    assert_eq!(c, Some(0));
    assert_eq!(out, "1.5\n");
    assert!(err.is_empty());

    // 5. Underflow su stack vuoto
    let (c, out, err) = run_rpn(&["-e", "hms"]);
    assert_eq!(c, Some(1));
    assert!(out.is_empty());
    assert!(
        err.contains("stack insufficiente per '→HMS': richiesti 1, presenti 0"),
        "Atteso errore stack insufficiente per '→HMS', ottenuto: {err}"
    );

    let (c, out, err) = run_rpn(&["-e", "h"]);
    assert_eq!(c, Some(1));
    assert!(out.is_empty());
    assert!(
        err.contains("stack insufficiente per '→H': richiesti 1, presenti 0"),
        "Atteso errore stack insufficiente per '→H', ottenuto: {err}"
    );

    // 6. REPL con lastx e undo
    let (code, stdout, stderr) = run_rpn_with_stdin(&["--stack"], "1.5 hms\nlastx\nu\nu\n");
    assert_eq!(code, Some(0));
    assert_eq!(stdout, "[1.3]\n[1.3, 1.5]\n[1.3]\n[1.5]\n");
    assert!(stderr.is_empty());
}

#[test]
fn test_cli_phase_8u_percent() {
    // 1. Operazioni esatte con flag -e (inclusi i casi HP della Fase 8u2)
    let cases: &[(&str, &str)] = &[
        ("200 10 %", "20\n"),
        ("200 10 % +", "220\n"),
        ("200 10 % %", "40\n"),
        ("50 10 %", "5\n"),
        ("int 200 10 %", "20\n"),
        ("int 7 50 %", "3\n"),
        ("2 3 + 50 %", "2.5\n"),
        ("2 3 + 50 % +", "7.5\n"),
        ("200 10 % 5 %", "1\n"),
        ("200 100 10 % +", "110\n"),
        ("200 dup 5 % +", "210\n"),
        ("200 10 % lastx", "10\n"),
    ];

    for (expr, expected) in cases {
        let (code, stdout, stderr) = run_rpn(&["-e", expr]);
        assert_eq!(code, Some(0), "Fallito per -e {}", expr);
        assert_eq!(stdout, *expected, "Stdout errato per -e {}", expr);
        assert!(stderr.is_empty(), "Stderr non vuoto per -e {}", expr);
    }

    // 2. Argomenti posizionali
    let (code, stdout, stderr) = run_rpn(&["200", "10", "%"]);
    assert_eq!(code, Some(0));
    assert_eq!(stdout, "20\n");
    assert!(stderr.is_empty());

    let (code, stdout, stderr) = run_rpn(&["200", "10", "%", "+"]);
    assert_eq!(code, Some(0));
    assert_eq!(stdout, "220\n");
    assert!(stderr.is_empty());

    let (code, stdout, stderr) = run_rpn(&["50", "10", "%"]);
    assert_eq!(code, Some(0));
    assert_eq!(stdout, "5\n");
    assert!(stderr.is_empty());

    // 3. REPL con lastx, sollevamento e undo (Fase 8u2: Y sopravvive nello stack)
    let (code, stdout, stderr) = run_rpn_with_stdin(&["--stack"], "2 3 + 50 %\nlastx\nu\nu\n");
    assert_eq!(code, Some(0));
    assert_eq!(stdout, "[5, 2.5]\n[5, 2.5, 50]\n[5, 2.5]\n[5, 50]\n");
    assert!(stderr.is_empty());

    // Verifica che dopo % il sollevamento sia abilitato (7 impila sopra [200, 20], non sovrascrive)
    let (code, stdout, stderr) = run_rpn_with_stdin(&["--stack"], "200 10 %\n7\n");
    assert_eq!(code, Some(0));
    assert_eq!(stdout, "[200, 20]\n[200, 20, 7]\n");
    assert!(stderr.is_empty());

    // 4. Underflow (arità 2: richiesti 2 operandi, errore se presenti 0 o 1)
    let (code, stdout, stderr) = run_rpn(&["-e", "%"]);
    assert_eq!(code, Some(1));
    assert!(stdout.is_empty());
    assert!(
        stderr.contains("richiesti 2, presenti 0"),
        "Atteso errore stack insufficiente per %, trovato: {stderr}"
    );

    let (code, stdout, stderr) = run_rpn(&["-e", "50 %"]);
    assert_eq!(code, Some(1));
    assert!(stdout.is_empty());
    assert!(
        stderr.contains("richiesti 2, presenti 1"),
        "Atteso errore stack insufficiente per 50 %, trovato: {stderr}"
    );

    let (code, stdout, stderr) = run_rpn(&["-e", "5 %"]);
    assert_eq!(code, Some(1));
    assert!(stdout.is_empty());
    assert!(
        stderr.contains("richiesti 2, presenti 1"),
        "Atteso errore stack insufficiente per 5 %, trovato: {stderr}"
    );

    // 5. Nessuna divisione per zero con %
    let no_zero_cases: &[(&str, &str)] = &[
        ("0 50 %", "0\n"),
        ("50 0 %", "0\n"),
        ("int 0 50 %", "0\n"),
        ("int 50 0 %", "0\n"),
    ];
    for (expr, expected) in no_zero_cases {
        let (code, stdout, stderr) = run_rpn(&["-e", expr]);
        assert_eq!(code, Some(0), "Fallito per -e {}", expr);
        assert_eq!(stdout, *expected, "Stdout errato per -e {}", expr);
        assert!(stderr.is_empty(), "Stderr non vuoto per -e {}", expr);
    }

    // 6. MOD resta invariato
    let (code, stdout, stderr) = run_rpn(&["-e", "-7 3 mod"]);
    assert_eq!(code, Some(0));
    assert_eq!(stdout, "2\n");
    assert!(stderr.is_empty());

    let (code, stdout, stderr) = run_rpn(&["-e", "5 0 mod"]);
    assert_eq!(code, Some(1));
    assert!(stdout.is_empty());
    assert!(
        stderr.contains("divisione per zero"),
        "Atteso divisione per zero per mod, trovato: {stderr}"
    );
}

#[test]
fn test_phase_9d_cli_conv_and_const() {
    // 1. rpn conv: elenca le conversioni disponibili (famiglie comprese) in una riga per voce
    let (code, stdout_conv, stderr) = run_rpn(&["conv"]);
    assert_eq!(code, Some(0));
    assert!(stderr.is_empty());
    assert!(stdout_conv.contains("[lunghezza] m → ft"));
    assert!(stdout_conv.contains("[temperatura] °C → °F"));
    assert!(stdout_conv.contains("[dati] GB → MiB"));
    // Tutte le 10 famiglie sono presenti nell'elenco
    for fam in &[
        "lunghezza",
        "massa",
        "temperatura",
        "volume",
        "velocità",
        "pressione",
        "energia",
        "angolo",
        "tempo",
        "dati",
    ] {
        assert!(
            stdout_conv.contains(&format!("[{fam}]")),
            "Famiglia '{fam}' mancante nell'elenco conv"
        );
    }

    // 2. rpn const: elenca i simboli delle costanti
    let (code, stdout_const, stderr) = run_rpn(&["const"]);
    assert_eq!(code, Some(0));
    assert!(stderr.is_empty());
    assert!(stdout_const.contains("c "));
    assert!(stdout_const.contains("299792458"));
    assert!(stdout_const.contains("h "));
    assert!(stdout_const.contains("6.62607015e-34"));
    assert!(stdout_const.contains("k_B"));
    assert!(stdout_const.contains("N_A"));

    // 3. rpn -e conv e rpn -e const
    let (code, stdout_e_conv, stderr) = run_rpn(&["-e", "conv"]);
    assert_eq!(code, Some(0));
    assert!(stderr.is_empty());
    assert_eq!(stdout_conv, stdout_e_conv);

    let (code, stdout_e_const, stderr) = run_rpn(&["-e", "const"]);
    assert_eq!(code, Some(0));
    assert!(stderr.is_empty());
    assert_eq!(stdout_const, stdout_e_const);

    // 4. Espressioni di conversione
    let (code, stdout, stderr) = run_rpn(&["-e", "1 conv m ft"]);
    assert_eq!(code, Some(0));
    assert!(stderr.is_empty());
    let val: f64 = stdout.trim().parse().expect("numero valido da stdout");
    assert!((val - (1.0 / 0.3048)).abs() < 1e-12);

    // Il postfisso `1 m ft conv` non esiste: la forma è `conv <da> <a>`. Un ramo postfisso
    // leggeva `tokens[2]` senza sapere dov'era la scansione e rompeva `2 1 conv m ft`.
    let (code, _stdout, stderr) = run_rpn(&["-e", "1 m ft conv"]);
    assert_eq!(code, Some(1));
    assert!(stderr.contains("sconosciuto") || stderr.contains("sconosciuta"));

    // 5. Espressioni con costanti
    let (code, stdout, stderr) = run_rpn(&["-e", "const c"]);
    assert_eq!(code, Some(0));
    assert!(stderr.is_empty());
    assert_eq!(stdout.trim(), "299792458");

    let (code, stdout, stderr) = run_rpn(&["-e", "const c 2 *"]);
    assert_eq!(code, Some(0));
    assert!(stderr.is_empty());
    assert_eq!(stdout.trim(), "599584916");

    // 6. Errori in italiano con suggerimento
    let (code, stdout, stderr) = run_rpn(&["-e", "1 conv foo ft"]);
    assert_eq!(code, Some(1));
    assert!(stdout.is_empty());
    assert!(
        stderr.contains(
            "unità sconosciuta: 'foo'. Usa 'conv' per l'elenco delle conversioni disponibili"
        ),
        "Messaggio d'errore errato: {stderr}"
    );

    let (code, stdout, stderr) = run_rpn(&["-e", "1 conv m baz"]);
    assert_eq!(code, Some(1));
    assert!(stdout.is_empty());
    assert!(
        stderr.contains(
            "unità sconosciuta: 'baz'. Usa 'conv' per l'elenco delle conversioni disponibili"
        ),
        "Messaggio d'errore errato: {stderr}"
    );

    let (code, stdout, stderr) = run_rpn(&["-e", "1 conv m kg"]);
    assert_eq!(code, Some(1));
    assert!(stdout.is_empty());
    assert!(
        stderr.contains("conversione non disponibile da 'm' a 'kg'. Usa 'conv' per l'elenco delle conversioni disponibili"),
        "Messaggio d'errore errato: {stderr}"
    );

    let (code, stdout, stderr) = run_rpn(&["-e", "const foo"]);
    assert_eq!(code, Some(1));
    assert!(stdout.is_empty());
    assert!(
        stderr.contains(
            "costante sconosciuta: 'foo'. Usa 'const' per l'elenco delle costanti disponibili"
        ),
        "Messaggio d'errore errato: {stderr}"
    );

    // 7. Modalità REPL
    let input = "conv\nconst\n1 conv m ft\nconst c\nq\n";
    let (code, stdout, stderr) = run_rpn_with_stdin(&[], input);
    assert_eq!(code, Some(0));
    assert!(stderr.is_empty());
    assert!(stdout.contains("[lunghezza] m → ft"));
    assert!(stdout.contains("299792458"));
}
