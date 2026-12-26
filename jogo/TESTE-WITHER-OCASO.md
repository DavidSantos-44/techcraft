# Ocaso · Wither

![Frente, perfil e três quartos em repouso e ataque](docs/ocaso-poses.jpg)

## Prévia Windows x64

Extraia o ZIP inteiro numa pasta nova, abra `INICIAR.cmd` e escolha Jogar. Use outra extração para repetir do zero.

1. Em **Astra Ocaso**, observe a carga, a explosão e a flutuação. Circule o chefe e confira o núcleo entre as costelas. Observe se as superfícies piscam quando a câmera se move.
2. Afaste-se e volte passando por 24 e 64 blocos. Procure lacunas nas juntas. Ao longe a aura some e o núcleo passa a ser um sprite.
3. Em **Ocaso Armadura**, confira os crânios e as costelas mais claros com 150 de vida.
4. Em **Ocaso Combate**, observe a alternância das três bocas. O chefe começa com 154 de vida. Acerte uma flecha carregada e confira o rugido, as partículas e a imunidade às próximas flechas. Use a espada para conferir dano, morte e recompensa. A plataforma pode ser destruída.

## Reprodução sem atlas local

Na pasta jogo, escolha um diretório novo para os mundos e use um adaptador Vulkan disponível.

```sh
export ASTRA_STAGE="$(mktemp -d)/ocaso"
cargo run --locked --profile test --example astra_ocaso -- "$ASTRA_STAGE"
cargo test --locked --lib --features render,visual-enderman-astra render::ocaso:: -- --include-ignored --nocapture --test-threads=1
cargo test --locked --test wither_farol_voo --test modelos_mobs --test telas_chefes
```

Para capturar, defina também `ASTRA_PORTRAIT=1` e `ASTRA_RGBA=/tmp/ocaso-three-attack.rgba` no teste ocaso_offscreen. Use front, side ou three com ou sem o sufixo -attack, ou armor. A saída é RGBA de 1152 × 1152.

## Medição de renderização

Linux, Vulkan llvmpipe em CPU, perfil de teste, 768 × 480, amostragem Bonito, seed 430111, raio de um chunk. A câmera fica fixa por distância. O teste alterna a plataforma vazia e a mesma plataforma com o chefe em quatro pares de 16 quadros por condição. Após o primeiro par de aquecimento, considera a mediana das três médias. Inclui envio, desenho e espera pela fila. Exclui apresentação, simulação, HUD e carregamento contínuo do mundo.

| Blocos | Grade | Triângulos | Sem chefe (ms / FPS) | Com chefe (ms / FPS) |
|---|---|---:|---:|---:|
| 7 | 1/32 | 26.114 | 2,3511 / 425,34 | 7,4211 / 134,75 |
| 36 | 1/16 | 7.286 | 0,8996 / 1.111,56 | 1,7414 / 574,24 |
| 76 | 1/8 | 1.436 | 0,6699 / 1.492,80 | 0,9043 / 1.105,81 |

Perto, o teste em CPU ficou abaixo de 180 FPS. Falta medir o jogo na GTX 1650 de 4 GB com o preset Bonito, repetindo a mesma câmera, resolução, raio e seed com e sem o chefe.
