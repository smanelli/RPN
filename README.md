# RPN — calcolatrice in notazione polacca inversa

Implementazione da riga di comando di una calcolatrice RPN, in Rust.

Stato: **fase 1** (scheletro, toolchain, design, workspace a crate). Il motore si implementa in
fase 2; la UI nativa macOS è in programma per le fasi 4–5. Piano completo in `DESIGN.md`.

## Struttura

| Crate | Cos'è |
|---|---|
| `crates/rpn-core` | il motore: stack, operazioni, errori. Zero dipendenze, non conosce né CLI né UI. |
| `crates/rpn-cli` | il binario `rpn`: frontend testuale. |
| `crates/rpn-ui-macos` | l'app macOS con i widget di sistema (fase 4). |

La UI dipende dal motore, mai il contrario: cambiare interfaccia significa aggiungere una crate
`rpn-ui-*` e togliere la precedente, senza toccare l'aritmetica.

## Build e test

```bash
bash scripts/check.sh     # fmt + clippy + test: la stessa cosa che girano l'hook e la CI
cargo build --release     # binario in target/release/rpn
cargo test --workspace    # solo i test
```

`bash scripts/install-hooks.sh` (una volta per clone) fa girare `check.sh` **a ogni commit**;
la pipeline GitHub Actions lo fa girare a ogni push e pull request (vedi `.github/workflows/ci.yml`).

Toolchain: Rust stable (installato via rustup, `~/.cargo/env` è in `~/.zshrc`).

## Uso previsto (fase 2+)

```bash
rpn 3 4 +              # -> 7        one-shot: i token dagli argomenti
rpn -e "3 4 + 2 *"     # -> 14       one-shot: la riga come stringa
rpn                    # REPL: una riga per volta, `q` per uscire
```

## Documenti

- `DESIGN.md` — ambito, decisioni prese **con la via di ritorno**, API proposta, fasi di lavoro.
- `LICENSE` — MIT.
