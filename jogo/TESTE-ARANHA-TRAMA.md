# Trama • aranhas de TechCraft

O pacote Win64 inclui o executável, o iniciador e duas cópias descartáveis de mundos. Extraia tudo em uma pasta nova. Execute **INICIAR.cmd** e escolha **Jogar**. Para restaurar o cenário, extraia em outra pasta.

## Roteiro de cinco minutos

1. Entre em **Trama Campo** no criativo. A plataforma tem dez aranhas das cavernas e uma parede de pedra ao fundo. Confira a coloração azul, os oito olhos, as marcas e as gotas verdes. Observe os joelhos e os pontos de apoio de cima e de lado.
2. Afaste-se e retorne. A seleção inicial usa menos de 24, de 24 a 64 e acima de 64 blocos. Saindo, as trocas ocorrem a 26 e acima de 66. Voltando, a 62 e abaixo de 22. Observe a legibilidade dos olhos.
3. Saia e volte ao mundo. Confira a variante das sobreviventes. A quantidade pode variar pelas regras de despawn.
4. Em **Astra Trama**, há uma aranha das cavernas em sobrevivência. Circule a parede e atraia a aranha para a outra face para observar a subida. A IA decide o percurso. Confira a reação ao dano, a mordida e a queda. A dificuldade afeta o veneno.
5. Compare a espécie comum nas capturas e em encontros noturnos. Os mundos preparados usam a variante das cavernas porque o jogo já a persiste. A espécie comum é transitória.

## Reprodução na pasta jogo

Use um caminho novo. O exemplo gera os dois mundos com seed 20261215 e relê os arquivos.

```sh
export ASTRA_STAGE="$PWD/trama-teste"
cargo run --locked --example astra_trama -- "$ASTRA_STAGE"
cargo test --locked --test dot_olho_aranha
cargo test --locked --features main-consolidada --lib -- render::trama:: spider render::umbra::tests --test-threads=1
cargo test --locked --features visual-aranha-astra --lib trama_offscreen -- --ignored --nocapture
```

Para cada captura, execute o último comando com ASTRA_PORTRAIT=1 e ASTRA_RGBA apontando para front.rgba, side.rgba, three.rgba, top.rgba, wall.rgba ou cave.rgba. Cada saída contém 1152 × 1152 pixels RGBA8.

![Frente, perfil, três quartos, cima, escalada e cavernas](docs/trama-poses.jpg)

## Limites

O modelo segue a especificação textual. Não havia JSON ou atlas da aranha no pacote recebido. As duas variantes usam o mesmo modelo, com 32.124, 6.148 e 2.498 triângulos incluindo o veneno. A malha é gerada uma vez por nível de detalhe. A camada de veneno só é desenhada na variante das cavernas.

A pose de parede utiliza o sinal de colisão da aranha das cavernas. O contato com o teto é visual, durante a escalada. A aranha comum mantém a locomoção da base. O arco de salto acompanha o deslocamento físico. A flexão de ataque usa o intervalo entre golpes e pode ocorrer sem nova mordida. Os testes de apoio verificam juntas e pontas em planos ideais. Terreno irregular, mudanças de direção e contato com quinas precisam de inspeção em jogo.

## Desempenho medido

Vulkan via llvmpipe, Mesa 25.0.7, LLVM 19.1.7, CPU Linux. Perfil de teste sem otimizações, 768 × 480, câmera frontal fixa sobre uma plataforma. O teste abre Trama Campo e reorganiza os mobs em filas. As amostras usam 1 de 1, 5 de 10 e 25 de 50 das cavernas. Há 1, 3 e 13 aranhas em pose de escalada por grupo. A cena usa o sinal de colisão e uma plataforma plana. As duas versões usam a mesma câmera e o mesmo piso em cada distância.

Cada célula mostra **FPS (ms por quadro)**. Mediana de três lotes de 16 quadros após descartar o primeiro lote de cada versão, alternando anterior e nova. Inclui preparação, envio e espera da GPU virtual. A cena isola o desenho dos mobs e do piso, sem HUD, streaming ou simulação completa. A rota oficial em Bonito na GTX 1650 e a meta de 180 FPS continuam sem validação.

| Mobs | Distância | Anterior | Trama |
|---:|---:|---:|---:|
| 1 | 13 | 372,8 (2,68) | 95,0 (10,53) |
| 1 | 36 | 1160,4 (0,86) | 714,8 (1,40) |
| 1 | 70 | 1359,6 (0,74) | 1040,8 (0,96) |
| 10 | 13 | 236,0 (4,24) | 26,7 (37,49) |
| 10 | 36 | 657,5 (1,52) | 126,1 (7,93) |
| 10 | 70 | 778,0 (1,29) | 311,7 (3,21) |
| 50 | 13 | 101,1 (9,89) | 6,8 (147,87) |
| 50 | 36 | 183,0 (5,46) | 27,6 (36,19) |
| 50 | 70 | 205,3 (4,87) | 62,5 (16,00) |

Houve regressão nas nove combinações. Com 50 aranhas a 13 blocos, o quadro passou de 9,89 para 147,87 ms em CPU. A aprovação depende de uma medição no hardware alvo com a mesma rota, resolução, seed, raio, preset e população.


## Integração da aprovação do dono (26/12)
David aprovou visualmente a draft 171. O candidato conjunto mantém as sete
famílias anteriores e reaproveita a infraestrutura carving/rig_test já
presente. Apenas cave_climbing ganha visibilidade interna; as regras
de IA, dano, veneno, drops, colisões e codecs continuam intactas.
O gate exige regressão completa Windows/Linux, seis capturas de Trama,
capturas das demais famílias, End ordinário e primeiro frame Windows sem
assets locais. Os tempos de llvmpipe acima são risco de renderização,
não medição da GTX 1650. Otimizações que alterem geometria, pixels ou
comportamento precisam de evidência separada; nenhum ganho Acer é alegado.
