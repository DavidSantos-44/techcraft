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
