//! Test di integrazione end-to-end per il binario CLI `rpn`.
//!
//! Vedi DESIGN.md, §5, §7 e decisioni D3, D8.

use std::process::Command;

fn run_rpn(args: &[&str]) -> (Option<i32>, String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_rpn"))
        .args(args)
        .output()
        .expect("esecuzione del binario rpn fallita");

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
fn test_no_arguments_exit_2() {
    let (code, stdout, stderr) = run_rpn(&[]);
    assert_eq!(code, Some(2));
    assert!(
        stdout.is_empty(),
        "Stdout deve essere vuoto in assenza di argomenti"
    );
    assert!(
        stderr.contains("USO:") || stderr.contains("Uso:"),
        "Stderr deve contenere l'uso del programma: {}",
        stderr
    );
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
        (&["pi"], "token sconosciuto"),
        (&["-e", "1 2 + bar"], "token sconosciuto"),
        // Numero non valido
        (&["1,5"], "numero non valido"),
        (&["3..2"], "numero non valido"),
        (&["-e", "4 ,5 +"], "numero non valido"),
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
}
