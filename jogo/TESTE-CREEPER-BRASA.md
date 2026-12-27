# Brasa • teste do Creeper

Extraia o ZIP Win64 em uma pasta nova. Abra **INICIAR.cmd** e escolha **Jogar**. Para recomeçar sem perder o progresso, extraia outra cópia. Use cópias dos mundos pessoais. Versões anteriores não leem o envelope BRS1 que identifica mundos com carregados vivos.

## Roteiro de cinco minutos

1. Entre em **Brasa Campo** no criativo. Há dez carregados na plataforma. Circule um deles e confira o rosto, o núcleo laranja e os arcos azuis. Procure cintilação nas juntas.
2. Voe para trás e volte. A troca inicial ocorre em 24 e acima de 64 blocos. Ao afastar, observe 26 e acima de 66. Ao voltar, observe 62 e abaixo de 22. Confira olhos e altura dos pés. De longe sobram pontos azuis.
3. Salve, saia e volte. Confira a aura dos sobreviventes. A contagem pode variar pelas regras normais do mundo.
4. Abra **Astra Brasa** em sobrevivência. Há um carregado oito blocos à frente. Aproxime-se até acender o pavio e recue além de cinco blocos ou interrompa a visão imediatamente. Observe a volta da escala. O pavio dura 1,5 s.
5. Em outra tentativa, ataque à distância e confira o flash e a queda. Restaure a cópia e deixe o pavio terminar para verificar a explosão e a remoção. Há risco de morte e dano à plataforma.

## Reprodução no diretório jogo

Use um caminho novo para ASTRA_STAGE. O exemplo gera e relê os dois saves com seed 20261215. A medição isolada usa a feature visual para evitar outras cenas de QA.

```sh
export ASTRA_STAGE="$PWD/brasa-teste"
cargo run --locked --example astra_brasa -- "$ASTRA_STAGE"
cargo test --locked --test dot_creeper
cargo test --locked --features main-consolidada --lib -- render::brasa:: save::brasa:: creeper render::umbra::tests --test-threads=1
cargo test --locked --features visual-creeper-astra --lib brasa_offscreen -- --ignored --nocapture
```

Para capturas, execute o último comando com ASTRA_PORTRAIT=1 e ASTRA_RGBA apontando para front.rgba, side.rgba, three.rgba, walk.rgba, swell.rgba ou charge.rgba. A saída é RGBA8 de 1152 × 1152.

![Frente, lado, três quartos, marcha, inchaço e carga](docs/brasa-poses.jpg)

## Desempenho medido

Vulkan via llvmpipe, Mesa 25.0.7, LLVM 19.1.7, CPU Linux. Perfil de teste sem otimizações, 768 × 480, câmera frontal fixa sobre uma plataforma. O teste abre Brasa Campo e reorganiza os mobs em filas. As amostras usam 1 de 1, 5 de 10 e 25 de 50 carregados. A versão anterior ignora a carga. As duas versões usam a mesma câmera e o mesmo piso em cada distância.

Cada célula mostra **FPS (ms por quadro)**. Mediana de três lotes de 16 quadros após descartar o primeiro lote de cada versão, alternando anterior e nova. Inclui preparação, envio e espera da GPU virtual. A cena isola o desenho dos mobs e do piso, sem HUD, streaming ou simulação completa. A rota oficial em Bonito na GTX 1650 e a meta de 180 FPS continuam sem validação.

| Mobs | Distância | Anterior | Brasa |
|---:|---:|---:|---:|
| 1 | 13 | 347,3 (2,88) | 192,8 (5,19) |
| 1 | 36 | 1151,7 (0,87) | 775,9 (1,29) |
| 1 | 70 | 1338,2 (0,75) | 1234,3 (0,81) |
| 10 | 13 | 275,5 (3,63) | 44,4 (22,52) |
| 10 | 36 | 791,8 (1,26) | 202,9 (4,93) |
| 10 | 70 | 950,8 (1,05) | 696,6 (1,44) |
| 50 | 13 | 161,2 (6,20) | 12,4 (80,89) |
| 50 | 36 | 317,8 (3,15) | 50,1 (19,95) |
| 50 | 70 | 341,9 (2,92) | 179,8 (5,56) |

Houve regressão em todas as combinações nesta máquina. Com 50 mobs a 13 blocos, o tempo por quadro subiu de 6,20 para 80,89 ms. O custo é maior na grade fina. Na GTX 1650, repetir o percurso no preset Bonito com resolução, raio, seed, posição e contagem fixos antes da aprovação.
