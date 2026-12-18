//! Test di integrazione per la Fase 9g: verifica degli invarianti architetturali della UI GTK
//! (barra del titolo CSD, fase di cattura del controller tastiera, e geometria dei tasti scientifici).

use std::process::Command;

#[test]
fn test_fase_9g_invarianti_headless_titlebar_controller_scientific_buttons() {
    let exe = env!("CARGO_BIN_EXE_rpn-app-gtk");
    let output = Command::new(exe)
        .arg("--verify-gtk-invariants")
        .output()
        .expect("Esecuzione di rpn-app-gtk con --verify-gtk-invariants fallita");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(
        output.status.success(),
        "La verifica degli invarianti GTK (--verify-gtk-invariants) e' fallita:\nSTDOUT:\n{stdout}\nSTDERR:\n{stderr}"
    );

    assert!(
        stdout.contains("ESITO: OK"),
        "L'output deve confermare 'ESITO: OK':\n{stdout}"
    );
    assert!(
        stdout.contains("CSD titlebar presente: OK"),
        "L'output deve confermare la CSD titlebar:\n{stdout}"
    );
    assert!(
        stdout.contains("PropagationPhase::Capture"),
        "L'output deve confermare la fase di cattura del controller:\n{stdout}"
    );
    assert!(
        stdout.contains("Tasti scientifici (12 slot) conformi"),
        "L'output deve confermare i tasti scientifici:\n{stdout}"
    );
}
