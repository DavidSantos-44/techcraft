# Fenda · Endermite

Base de main em `12f2ee9defb3e89b49f7d6f904ba24a2b62c0551`. A opção `visual-endermite-astra` entra em `main-consolidada`. O acesso continua restrito à sessão nativa EMQ1 já existente. O atlas original embutido dispensa a folha local anterior nesse modo. IA, regras de acesso, spawn, dano e formato do save permanecem intactos.

![Frente, três quartos, lado e movimento](docs/fenda.jpg)

## Modelo e movimento

O identificador existente `MobKind::Endermite` mantém o nome Endermite. O módulo interno `fenda` segue a lista do JSON, que soma 19 entradas apesar das 17 citadas no texto.

| Índice | Peça |
|---|---|
| 0 | Cabeça |
| 1–5 | Segmentos do dorso à cauda |
| 6 / 8 | Antenas esquerda e direita |
| 7 / 9 | Mandíbulas esquerda e direita |
| 10–17 | Quatro pares de pernas, esquerda e direita |
| Camada dinâmica | Partículas roxas do sistema existente |

O JSON traz poses, pivôs e totais, sem mapa de ocupação. A escultura procedural usa os renders como guia e o PNG fornecido como paleta. A distribuição por peça é aproximada. Escala 0,33, olhos e faixas com emissão independente da luz, onda defasada pelo deslocamento, pernas em oposição, respiração e articulações faciais por tempo. As partículas sobem e expiram entre 0,6 e 1,2 s.

| Distância em blocos | Grade | Triângulos da malha |
|---|---|---:|
| < 24 | 1/32 | 6.850 |
| 24 a 48 | 1/16 | 2.266 |
| > 48 | 1/8 | 1.062 |

As três malhas são pré-calculadas e instanciadas por peça. A malha próxima contém 6.578 voxels, ante 6.307 no pacote incluindo partículas. Os cubos temporários ficam fora da contagem de triângulos. A emissão cessa no LOD distante e as partículas já emitidas terminam a vida normalmente.

## Desempenho medido

Vulkan em CPU llvmpipe, Mesa 25.0.7, LLVM 19.1.7. Teste Rust fora da tela a 768 × 480, seed 20261212, câmera a 4 blocos, grade de instâncias animadas 25 blocos acima do terreno, com partículas e envio do chunk. Dez quadros de aquecimento e vinte medidos por carga, sincronização a cada quadro. O tempo médio inclui atualização visual, preparação de buffers e desenho. Exclui simulação completa e apresentação em janela.

| Endermites | FPS médio | ms/quadro | FPS do pior quadro |
|---:|---:|---:|---:|
| 1 | 488,30 | 2,05 | 419,33 |
| 10 | 126,36 | 7,91 | 75,44 |
| 50 | 18,66 | 53,59 | 4,16 |

As cargas de 10 e 50 ficaram abaixo de 180 FPS nesta máquina. O ensaio é curto, com alta variação na maior carga. A GTX 1650 não estava disponível. O cenário sintético permite várias instâncias sem alterar o limite de uma entidade na sessão EMQ1.

## Verificação

Na pasta `jogo`, use os comandos abaixo.

```sh
cargo test --locked --features visual-endermite-astra --lib -- fenda:: endermite --nocapture
cargo test --locked --features visual-endermite-astra --lib fenda_offscreen -- --ignored --nocapture
cargo test --locked --features main-consolidada --lib -- fenda:: endermite --nocapture
```

Na configuração isolada passaram 5 testes, sem falhas. Cobrem amostras das poses, onda e oposição das pernas, partículas, LOD e duração nativa. O benchmark manual ignorado pelo filtro normal passou em execução separada. As quatro capturas vêm desse mesmo renderizador com câmera de retrato. A validação visual final em jogo continua com David.

Na configuração consolidada, os mesmos 5 testes passaram com 0 falhas e 1.404 filtrados. A suíte completa ficou fora desta execução.
