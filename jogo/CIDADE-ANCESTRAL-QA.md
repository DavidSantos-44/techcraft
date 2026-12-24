# Cidade Ancestral · prévia isolada

Use uma pasta nova e descartável. A compilação com `qa-cidade-ancestral` grava o envelope CTS1 nos mundos que incluem a superfície. Para reabrir, mantenha a mesma feature. Não leve mundos de produção para essa pasta.

Dentro de `jogo`, com o diretório de destino padrão do Cargo, execute em Linux

```sh
cargo build --locked --release --features render,qa-cidade-ancestral --bin jogo-voxel-david
cargo run --locked --features qa-cidade-ancestral --example astra_cidade -- ../cidade-qa
cp target/release/jogo-voxel-david ../cidade-qa/
(cd ../cidade-qa && ./jogo-voxel-david)
```

No Windows, copie o .exe correspondente para a pasta gerada e execute ali. O preparador verifica a placa e os quatro baús após salvar e reabrir. Para reduzir a escuridão, defina a variável de ambiente `TECHCRAFT_INTENSIDADE_TREVAS` antes de iniciar. Use 0 para desligar a parte visual, 0.5 para metade ou 1 para intensidade integral.

## Roteiro de cinco minutos

1. **0–1 min** — Abra o mundo de seed 7 em sobrevivência. Parta de (105,5 · 23 · 267,5) agachado, siga a lã em X=105 para Z menor. Ao passar por Z=262, confira que andar assim não dispara o sensor.
2. **1–2 min** — Corra no piso de pedra em X=104, Z=262. Confira partículas no sensor em X=107, som e escurecimento. Salve e reabra após o primeiro aviso.
3. **2–3 min** — Vá agachado à torre em (125, 23, 253). Abra o baú e confira botas com Passo velado e fragmento. A abertura também pode provocar um aviso.
4. **3–4 min** — Volte ao gritador em (101, 23, 262). Use o botão direito com intervalos de mais de 10 segundos até completar quatro gritos, contando os anteriores. Afaste-se ao ver o chão se abrir.
5. **4–5 min** — Observe o guardião à distância. Faça barulho atrás de uma parede e procure o ataque sônico. Afaste-se em silêncio. Confira a persistência do chefe salvando e reabrindo antes que ele se enterre.

Para repetir os testes específicos

```sh
cargo test --locked --features qa-cidade-ancestral --test cidade_ancestral -- --nocapture --test-threads=1
cargo test --locked --features render,qa-cidade-ancestral --lib cidade_ancestral_app
```

## Integração na Prévia Geral 26 (merge do PR #154)

Integrado somente como perfil experimental `qa-cidade-ancestral`, igual às
Câmaras de Desafio (#153); nada disto entra no jogo normal. No merge os IDs
do Astra foram remapeados porque colidiam com o jogo atual:

- Blocos 3100–3104 (veia, sensor, gritador, catalisador, vela de âmbar) e
  itens 3100–3105 (os cinco colocáveis + fragmento de disco), registrados
  só com a feature; bloco e item são ligados pela tabela `BLOCOS`/`ITENS`.
- Tiles 1251–1258 no fim do atlas (final 1259, faixa transparente sem a
  feature, como a das Câmaras QA), sem deslocar nenhum tile existente.
- Encantamento Passo velado no próximo ID livre: 6 sozinho, 9 com
  `qa-camaras` (6–8 ocupados). O nível no save fica em bits fixos livres
  do campo de encantamentos, então não depende desse ID.
- Envelope de save CTS1 é o mais externo: CTS1 → CAM1 (Câmaras QA) →
  v120 → v119 → v118 → v116 → v115 → v114 → resto/v113 nativa. Sem a
  feature, um save CTS1 é recusado como versão não suportada. Saves do
  perfil do Astra antes do merge (IDs 1150–1155) não são compatíveis.
- Correção da revisão: gritador nascido de catalisador grita e conta
  aviso, mas não invoca o guardião (a marca persiste no CTS1).

Divergências conhecidas, registradas e não corrigidas nesta integração:
frequências de vibração divergem da tabela clássica em alguns eventos;
Passo velado reduz o raio do passo em vez de acelerar o andar agachado;
o saque dos baús é fixo (botas com Passo velado, fragmento, diamantes e
maçãs douradas) em vez de uma tabela ponderada; gritador colocado pelo
jogador ainda pode invocar o guardião.
