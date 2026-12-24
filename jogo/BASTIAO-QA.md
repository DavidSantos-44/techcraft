# Bastião do Nether · prévia isolada

Use uma pasta descartável. O perfil `qa-bastiao` grava estado de fauna no envelope BST1 e usa IDs próprios. Mantenha a mesma compilação para reabrir. Não carregue saves de produção.

## Preparação

No diretório `jogo`, com o destino padrão do Cargo em Linux

```sh
cargo build --locked --release --features render,qa-bastiao --bin jogo-voxel-david
cargo run --locked --features qa-bastiao --example astra_bastiao -- ../bastiao-qa
cp target/release/jogo-voxel-david ../bastiao-qa/
(cd ../bastiao-qa && ./jogo-voxel-david)
```

No Windows, copie o executável .exe para a pasta gerada e abra ali. O preparador recusa pastas existentes. Para repetir do início, use uma nova pasta. Ele gera 25 chunks com a seed 7 e reabre o arquivo para conferir dimensão, placa, inventário, criaturas e baús.

## Roteiro de cinco minutos

1. **0–1 min** — Entre no mundo QA em sobrevivência. A entrada fica em X=-279,5, Y=135, Z=-318,5, olhando para o centro em Z=-344. Mantenha as botas de ouro. Aponte para o suíno à frente e jogue um lingote com Q. Espere a devolução. Repita e salve durante a espera.
2. **1–2 min** — Reabra e confira se recebe uma única recompensa da segunda troca. Siga para a margem em X=-273, Z=-323. Use o botão direito na criatura da lava com a sela, clique novamente para montar e selecione a vara. Compare o movimento com e sem a vara. Volte à terra antes de usar Ctrl para descer.
3. **2–3 min** — Avance pelo eixo central de pedra. Aproxime-se do bruto com as botas equipadas e jogue ouro. Confira se continua hostil. A investida dele pode matar o jogador. Use a espada e as maçãs da barra.
4. **3–4 min** — Procure o gerador em (-280, 135, -339). Observe os cubos de magma. Atravesse a passagem central sobre a lava e abra um baú em (-276, 135, -344) ou (-284, 135, -344). Recolha o saque e observe a reação dos guardas próximos.
5. **4–5 min** — Salve e reabra. Verifique se o baú retirado continua vazio, se o ouro minerado continua ausente e se não surgiram cópias de guardas mortos. Na entrada, remova as botas para testar a reação do suíno comum.

## Integração

O carregador existente procura os nomes de `CAMINHOS` em `src/bastiao/mod.rs` na pasta de texturas do pacote local, com extensão .png. Sem imagem local, o atlas usa o desenho procedural. As vozes e folhas de entidades passam pelos recursos já presentes de porco e suíno zumbificado. O perfil não distribui arquivos de terceiros.

As quatro variantes têm um centro por quadrante, dado por `centro(seed_da_dimensao, variante)`. Entrada de mobs pelo portal exige atravessar com o jogador. A sela persiste. Depois de reabrir, monte novamente. O brilho espectral é uma iluminação temporária do modelo visível.

## Testes específicos

```sh
cargo test --locked --features qa-bastiao --test bastiao -- --test-threads=1 --nocapture
cargo test --locked --features render,qa-bastiao --lib bastiao_app
```
