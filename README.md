# RPN — calcolatrice in notazione polacca inversa

Implementazione da riga di comando di una calcolatrice RPN, in Rust.

Stato: **fase 1** (scheletro, toolchain, design). Il motore si implementa in fase 2.

## Build e test

```bash
cargo build --release     # binario in target/release/rpn
cargo test                # test unitari + di integrazione
cargo clippy -- -D warnings
```

Toolchain: Rust stable (installato via rustup, `~/.cargo/env` è in `~/.zshrc`).

## Uso previsto (fase 2+)

```bash
rpn 3 4 +              # -> 7        one-shot: i token dagli argomenti
rpn -e "3 4 + 2 *"     # -> 14       one-shot: la riga come stringa
rpn                    # REPL: una riga per volta, `q` per uscire
```

## Documenti

- `DESIGN.md` — ambito, decisioni prese **con la via di ritorno**, API proposta, fasi di lavoro.
