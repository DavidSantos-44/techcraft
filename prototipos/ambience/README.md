# TechCraft · campo ambiental headless

Protótipo Rust da [issue #3](https://github.com/DavidSantos-44/techcraft/issues/3), isolado do jogo. Sem dependências externas, janela, GPU, rede ou assets. Frentes, clima local e estado superficial se alimentam do mesmo campo.

## Reproduzir

Rust/Cargo 1.85.1; na raiz `prototipos/ambience/`:

```sh
cargo fmt --check
cargo clippy --offline --all-targets -- -D warnings
cargo test --offline --release -- --nocapture --test-threads=1
cargo run --offline --release --example benchmark > amostras.csv 2> benchmark.txt
```

`resultados/testes.txt` inclui números das fixtures; `resultados/amostras.csv` guarda duração bruta dos lotes medidos em nanossegundos, uma linha por repetição. `RELATORIO.md` descreve o contrato com o jogo, decisões, limites e orçamento. Os 180 FPS permanecem requisito de integração e não foram medidos neste headless.

## Entradas

`Field::new(seed)` + `prepare(x,z,ms)` → consulta exata de quantos pontos forem necessários via `Prepared::sample(x,z,terrain)`. `Field::sample` é o caminho direto, inclusive para referência. `Session` controla relógio monotônico, filtro do ouvinte/jogador e tiles de superfície. `Session::save`/`load` retomam o estado; o jogo grava de forma atômica. Consulte os comentários em `src/` e as fixtures em `tests/campo.rs`.
