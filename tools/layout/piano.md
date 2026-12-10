# Piano di modifica del layout

## programmer / base — 4 tasti (da `base_button_specs` in `crates/rpn-layout/src/spec.rs` 1272-1307)

costanti che questo gruppo legge: `BASE_BUTTON_Y`, `BASE_BUTTON_STEP`, `BASE_BUTTON_WIDTH`, `BASE_BUTTON_HEIGHT`

- **larghezza: 4 tasti insieme, 2 punti** (70 → 72)
  - misura uniforme del gruppo: e' la costante di larghezza
    - candidata in `geometry.rs`: `BASE_BUTTON_WIDTH`: 70 → 72

Verifica: `cargo test -p rpn-layout` poi `bash tools/layout/check_dump.sh` (rigenera il dump e lo confronta: se il codice non corrisponde alla proposta, esce diverso).

## programmer / keypad — 4 tasti (da `keypad_button_specs_programmer` in `crates/rpn-layout/src/spec.rs` 374-630)

costanti che questo gruppo legge: `KEYPAD_COLS_*`, `KEYPAD_ROWS_Y`, `KEYPAD_ROW_STEP`, `KEYPAD_BUTTON_WIDTH`, `KEYPAD_BUTTON_HEIGHT`

- **x: 4 tasti insieme, 8 punti** (184 → 192)
  - tutti i tasti alla stessa x si sono mossi dello stesso passo: e' la costante di colonna da aggiornare di 8
    - candidata in `geometry.rs`: `CAPSULE_START_X_PROGRAMMER`: 184 → 192
    - candidata in `geometry.rs`: `CAPSULE_START_X_SCIENTIFIC`: 184 → 192
    - candidata in `geometry.rs`: `CAPSULE_START_X_STANDARD`: 184 → 192
    - candidata in `geometry.rs`: `KEYPAD_BOTTOM_COLS[2]`: 184 → 192
    - candidata in `geometry.rs`: `KEYPAD_COLS_PROGRAMMER[2]`: 184 → 192
    - candidata in `geometry.rs`: `MEMORY_BUTTON_COLS[0]`: 184 → 192

Verifica: `cargo test -p rpn-layout` poi `bash tools/layout/check_dump.sh` (rigenera il dump e lo confronta: se il codice non corrisponde alla proposta, esce diverso).

