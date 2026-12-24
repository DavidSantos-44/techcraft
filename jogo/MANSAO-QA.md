# Mansão e Saqueadores · perfil de teste

Use uma pasta nova. A feature `qa-mansao` acrescenta IDs e, quando há estado para salvar, o envelope MSA1. Use a mesma feature para reabrir o mundo. Não use saves de produção.

## Preparar

Em `jogo`, com o destino padrão do Cargo em Linux, execute

```sh
cargo build --locked --release --features render,qa-mansao --bin jogo-voxel-david
cargo run --locked --features qa-mansao --example astra_mansao -- ../mansao-qa
cp target/release/jogo-voxel-david ../mansao-qa/
(cd ../mansao-qa && ./jogo-voxel-david)
```

No Windows, copie o .exe para a pasta gerada e execute ali. O preparador recusa pastas existentes. A seed 1000 usa uma floresta sombria e uma vila naturais. A trilha curta, placa e equipamentos são exclusivos da prévia. O preparador salva e reabre para conferir os moradores, guardas, baús, placa, sino e jogador.

## Roteiro manual de cinco minutos

1. **0–1 min** — Use a dificuldade Fácil para três ondas. Entre em sobrevivência em (43,5 · 137 · 41,5) olhando para o norte. O capitão com estandarte está no corredor de entrada. Derrote-o e confira o aviso de mau presságio. O totem já está na mão secundária.
2. **1–2 min** — Se quiser testar a mansão antes do cerco, o baú térreo fica em (56, 137, 33). A escada ao fundo leva ao invocador. Para iniciar a invasão, volte pela entrada e caminhe ao sul, aumentando Z em direção a (43, 137, 89).
3. **2–3 min** — Confira a barra de ondas. Use o botão direito no sino em (46, 138, 92). Observe o destaque dos invasores próximos. Defenda os aldeões e use o arco contra os besteiros.
4. **3–4 min** — Salve e reabra na segunda onda. Confira a barra e a bruxa. Na terceira, afaste-se da investida e derrote o cavaleiro após a queda do devastador. Observe presas e espíritos.
5. **4–5 min** — Se vencer, abra o comércio do agricultor. Uma oferta sem usos de 20 trigos deve cobrar 14. Confira o saldo depois de comprar. Em uma cópia separada, deixe morrer o último aldeão para verificar a derrota sem recompensa.

O posto da seed 1000 fica em (-99, 162, -423). Para uma inspeção adicional, verifique a jaula a leste, o capitão no topo, o acesso por escada e se o saque permanece retirado depois de salvar.

## Recursos locais e testes

As texturas opcionais são `block/sino_vila.png` e `item/totem_vida.png` dentro da pasta de texturas usada pelo pacote do jogo. Sem esses arquivos o atlas desenha as duas. Os modelos e efeitos sonoros reutilizam os caminhos locais do jogo e a representação procedural. O sino usa o timbre Bell.

```sh
cargo test --locked --features qa-mansao --test mansao -- --test-threads=1 --nocapture
cargo test --locked --features render,qa-mansao --lib mansao_app
```
