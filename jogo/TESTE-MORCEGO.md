## Morcego nativo • Vesper

Base da main em `12f2ee9defb3e89b49f7d6f904ba24a2b62c0551`. Mapeamento interno MobKind::Bat → Morcego. A feature visual-morcego-astra entra em main-consolidada. O acesso continua pela sala qa-morcego-nativo com token assinado. Sem spawn natural novo ou alteração de save.

![Asas abertas, voo e repouso visto de dois ângulos](docs/vesper.jpg)

Capturas do renderizador em cena controlada. O teto só compõe a cena. Reconstrução procedural original baseada nas poses, paleta e referências do pacote. O JSON não contém a lista de voxels, então há diferenças em relação aos 12.006 triângulos de referência.

- Oito partes com malhas reutilizadas em lote. Membranas de dupla face com atraso nas pontas, orelhas e pés oscilantes, inclinação nas curvas.
- Ajuste da trajetória nativa com guinadas e variação de altura. Preserva direção ao soltar o teto. Interpolação visual para pendurar, fechar os olhos, envolver o corpo com as asas, respirar e despertar.
- Seleção inicial por distância com histerese de meio bloco nas trocas.

| Grade | Distância inicial | Triângulos |
|---|---|---:|
| 1/32 | abaixo de 6,5 | 11.894 |
| 1/16 | 6,5 a 9,5 | 1.388 |
| 1/8 | acima de 9,5 | 154 |

## Desempenho

Vulkan por CPU via llvmpipe Mesa 25, 768×480, terreno gerado com seed 20261212, formação em grade, 10 quadros de aquecimento e 20 medidos com sincronização. Inclui poses e renderização. Falta validar a sala assinada, a simulação completa e o preset normal na GTX 1650. A amostra curta é sensível a picos.

Antecipar o LOD distante e simplificar asas e orelhas ajudou a 10 blocos com 50 morcegos. A primeira rodada deu 37,46 FPS e 26,694 ms. A final ainda ficou abaixo de 180 FPS nessa distância. A 8 blocos o custo continua alto.

| Blocos | Morcegos | FPS | Média (ms) | Pior (ms) |
|---:|---:|---:|---:|---:|
| 15 | 1 | 555,22 | 1,801 | 3,247 |
| 15 | 10 | 389,86 | 2,565 | 6,839 |
| 15 | 50 | 159,63 | 6,264 | 10,254 |
| 26 | 1 | 802,76 | 1,246 | 2,611 |
| 26 | 10 | 556,66 | 1,796 | 2,235 |
| 26 | 50 | 273,61 | 3,655 | 4,021 |
| 6 | 1 | 232,82 | 4,295 | 6,186 |
| 8 | 1 | 542,30 | 1,844 | 3,229 |
| 8 | 10 | 116,23 | 8,604 | 50,993 |
| 8 | 50 | 32,63 | 30,647 | 219,259 |
| 10 | 1 | 690,94 | 1,447 | 1,816 |
| 10 | 10 | 362,81 | 2,756 | 4,398 |
| 10 | 50 | 149,76 | 6,677 | 8,054 |

## Testes direcionados

Geometria, lotes e LOD, repouso e soltura passaram nas duas configurações. A suíte completa não foi executada.

- visual-morcego-astra — 3 passaram, 0 falharam, 1 manual ignorado e executado à parte com sucesso.
- main-consolidada sem features padrão — 3 passaram, 0 falharam, 1.405 filtrados.

~~~sh
cargo test --locked --no-default-features --features main-consolidada --lib -- vesper bat_native morcego --nocapture
cargo test --locked --features visual-morcego-astra --lib -- vesper_offscreen --ignored --nocapture
~~~
