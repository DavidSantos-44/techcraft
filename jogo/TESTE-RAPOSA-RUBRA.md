## Rubra • Raposa

Base da main no início da frente `12f2ee9defb3e89b49f7d6f904ba24a2b62c0551`. Branch `astra/raposa-visual`, draft para revisão, sem merge.

![Frente, três quartos, lado, corrida, mergulho v2 de perfil e em três quartos, sono, item, neve e filhote](docs/rubra.jpg)

### Modelo integrado

- `rubra` identifica o renderizador. `MobKind::Fox` → Raposa, `Variante::Vermelha` → Raposa vermelha, `Variante::Neve` → Raposa da neve. Feature `visual-raposa-astra` incluída em `main-consolidada`.
- O JSON contém poses, pivôs e totais, sem ocupação voxel a voxel. Escultura procedural pela referência, com 302 triângulos acima dos 18.218 na pose base. Paleta gerada em código pelas amostras de cor do atlas enviado. Nenhum arquivo de textura ou modelo é carregado em runtime. A imagem da documentação é uma captura do renderizador.
- Trote diagonal, extensão e compressão no galope, farejo em busca de comida ou passeio, orelhas reativas, cauda com atraso nas duas partes, sono com olhos fechados, respiração e orelhas móveis. A ponta segue a transformação da base para evitar uma abertura na junta. Há ajustes de ângulo para a curvatura e para envolver o corpo no sono.
- Filhote com escala 0,58 e cabeça, focinho e orelhas a 0,75. O anexo pede proporção maior sem fornecer os fatores numéricos dessas peças. O cacho de frutas acompanha o focinho para qualquer item carregado. A pilha real, a troca e o drop permanecem no sistema existente.
- O único acréscimo em mobs.rs é uma leitura do tempo desde o salto de caça. O mergulho usa a velocidade vertical e a pose v2 com tronco a −38°, cabeça a −72° e focinho a −76°. A compressão ocorre no começo do impulso, sem atrasar a trajetória da IA. Ao detectar pouso em neve, emite partículas do sistema existente, abaixa a cabeça e sacode. O efeito depende de acompanhar o salto enquanto a raposa está visível. Sem estado de sentar na base.
- Sem mudanças em spawn, física, save ou workflows. O teste visual em neve no mundo ainda precisa de revisão. As imagens de referência desta PR mostram as poses isoladas.

### Geometria por indivíduo

| Grade | Base | Com item |
|---|---:|---:|
| 1/32 | 18.520 | 18.774 |
| 1/16 | 1.204 | 1.306 |
| 1/8 | 312 | 350 |

Malhas por parte pré-calculadas na inicialização. A variante de neve usa as mesmas malhas. O nível distante reúne a cauda em uma peça. A distância inicial usa 12 e 32 blocos, com histerese de um bloco em cada sentido. O lote comporta 128 raposas por nível, com retorno ao desenho anterior no excedente.

### Comparação com a main

O benchmark executa o caminho original `App::mob_vertices` da base e o novo renderizador no mesmo binário. Usa as mesmas raposas adultas vermelhas, posições, fase de trote, câmera e terreno dentro de cada par. Seed 20261212, Vulkan offscreen llvmpipe via CPU, Mesa 25.0.7, 768 × 480, perfil test. Dez quadros de aquecimento, vinte cronometrados esperando a conclusão do desenho. Inclui geração de vértices ou transformações, envio e desenho. Sem simulação, interface ou apresentação. A distância é até o centro do grupo, com espaçamento proporcional para enquadrar todos.

| Blocos | Raposas | Main FPS | Rubra FPS | Main ms | Rubra ms |
|---:|---:|---:|---:|---:|---:|
| 8 | 1 | 912,29 | 365,15 | 1,096 | 2,739 |
| 8 | 10 | 407,19 | 42,48 | 2,456 | 23,542 |
| 8 | 50 | 115,90 | 11,35 | 8,628 | 88,100 |
| 14 | 1 | 1.032,32 | 723,82 | 0,969 | 1,382 |
| 14 | 10 | 261,88 | 389,18 | 3,819 | 2,569 |
| 14 | 50 | 173,09 | 87,11 | 5,777 | 11,480 |

A primeira versão usava o detalhe máximo até 16 blocos e mediu 16,76 FPS com 50 a 14 blocos. Antecipei a troca para 12. O custo continua alto com grupos próximos. O pior quadro de Rubra com 50 a 8 blocos levou 256,784 ms. A main teve um pico de 33,773 ms com 10 a 14 blocos, o que afeta aquela comparação curta. Não havia GTX 1650 disponível para validar os 180 FPS.

### Revisão no jogo

1. Em floresta ou planície fria, observar o trote, aproximar-se para provocar fuga e conferir o galope. Cruzar os limites de LOD e voltar.
2. Soltar bagas doces perto de uma raposa sem item. Observar o focinho e o balanço das frutas. Durante o dia, afastar ameaças e aguardar o sono.
3. Na taiga nevada, observar a pelagem de neve e colocar uma galinha ou coelho a 2–5,5 blocos. Verificar a descida de focinho, patas traseiras elevadas e respingo no pouso.
4. Comparar adulto e filhote, salvar e reabrir o mundo para conferir a variante e o item.

### Testes

- Biblioteca com `visual-raposa-astra`, quatro threads, sem filtro — 1.082 aprovados, 0 falhas e 50 ignorados.
- Filtros `rubra fox raposa` — 12 aprovados e 0 falhas tanto na configuração visual quanto com `--no-default-features --features main-consolidada`. São casos repetidos. Incluem 100 amostras da junta da cauda, orientação do mergulho, variantes, escalas, camadas, histerese, caça, sono e persistência.
- `cargo test --locked --features visual-raposa-astra --lib -- rubra_offscreen --ignored --nocapture` — aprovado separadamente. Dez capturas com o pipeline novo. Após iniciar a suíte, ajustei apenas a câmera do teste de retratos para enquadrar o sono e acrescentar o mergulho em três quartos. Reexecutei os testes filtrados e os dois retratos.
