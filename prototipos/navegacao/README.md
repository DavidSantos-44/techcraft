# TechCraft · laboratório de navegação voxel

Protótipo para revisão do Muse ([issue #1](https://github.com/DavidSantos-44/techcraft/issues/1)). Crate Rust sem dependências externas, janela, GPU, rede ou assets. Não é a IA do jogo nem altera a build principal.

## Rodar

Rust/Cargo 1.85.1 testado. A partir de `prototipos/navegacao/`:

```sh
cargo fmt --check
cargo clippy --offline --all-targets -- -D warnings
cargo test --offline --release -- --nocapture --test-threads=1
cargo run --offline --release --example laboratorio > frames-e-latencias.csv 2> benchmark.txt
cargo test --offline --release --test social bench_social_only -- --ignored --nocapture
```

`resultados/testes.txt` registra a matriz; `benchmark.txt`, `frames-e-latencias.csv` e `social-microbench.txt` separam a carga de movimento, a fila de rotas e o teste social isolado. O CSV usa nanossegundos de tempo de parede; `wait_ticks` são ticks do scheduler, não ticks físicos. Um frame simulado a 180 Hz não significa renderização medida a 180 FPS. Os tempos não são determinísticos; fixtures, seeds, decisões, rotas e invariantes são reproduzíveis no domínio testado.

- `world`, `fixtures`: blocos, altura e edição.
- `graph`, `regions`, `portals`, `incremental`: geometria, perfis e snapshots.
- `search`, `cache`, `scheduler`, `flee`: pedidos, prioridades, resultados e escolha de fuga.
- `physics`, `steering`, `herd`, `perception`, `lod`: execução, contexto social e níveis de detalhe.

Veja [RELATORIO.md](RELATORIO.md) para as medições, falhas e contrato de integração. O exemplo `laboratorio` usa um perfil por execução e não substitui o teste do jogo no hardware do David.
