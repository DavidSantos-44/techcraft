# TechCraft · navegação voxel headless

**Para revisão do Muse, não para ativação automática.** O protótipo passou a matriz de colisão, alcançabilidade e confinamento no domínio testado. No teste de 256 agentes, o P99 de movimento foi **0,329 ms**, mas o máximo foi **0,600 ms**. O lote de reconstrução incremental de dois chunks e dois perfis chegou a **12,54 ms**. Não rodar reconstrução nem seleção em massa de destinos de fuga na thread de render. Os **180 FPS na GTX 1650** continuam sendo requisito e não foram validados por este teste.

## Arquitetura e decisões

- **Mundo e suporte.** Chunks de 16×16×256, blocos sólidos, ar, água, cercas, lajes e escadas, fixtures explícitas e terreno procedural por seed. O mundo de teste usa um byte por bloco e guarda o fim ocupado da coluna para limitar varredura. Formas: cerca protótipo é uma célula inteira de 1,5 bloco; laje inferior de 0,5; escada dupla voltada a +X. Em produção, trocar por formas e orientações reais, não manter essas simplificações como regra de gameplay.
- **Uma geometria, várias vistas.** Candidatos esparsos por X/Z guardam alturas de suporte em meios blocos, incluindo lajes, e lâmina de água onde aplicável. Vistas de espécie descartam nós sem espaço e transições sem varredura executável. A topologia tem superfícies, regiões intrachunk conectadas por arestas de mão dupla e portais dirigidos entre chunks. Quedas podem ser unidirecionais. Há várias alturas válidas no mesmo X/Z, sem conexão vertical automática. Na água funda, só fica a superfície que alcança uma margem por uma saída dirigida e validada; o corpo não ganha autorização de nado só por ter `swim=true`.
- **Busca.** A* local opera no grafo fino, com heurística horizontal dividida pela velocidade máxima. A busca hierárquica é uma variante reduzida de [HPA*](https://webdocs.cs.ualberta.ca/~mmueller/ps/2004/hpastar.pdf): usa o menor custo de uma passagem como aproximação para escolher um corredor de regiões, sem tabela de todos os pares de portais. O refinamento comprova cada transição, inclusive os caminhos internos; se o corredor não bastar, a busca fina retoma no grafo completo antes de declarar impossibilidade. Escolhi isso em vez de manter tabelas quadráticas com invalidação cara, aceitando rotas subótimas. Fuga combina Dijkstra de alcance limitado e A* ponderado até o alvo. O escore inclui distância à ameaça, oclusão, manada, custo de chegar, água e risco de queda no destino; não garante risco mínimo ao longo de todo o percurso. `Complete`, `Partial`, `ProvenUnreachable` e `BudgetExceeded` têm semânticas diferentes: nem parcial nem esgotamento autorizam um negativo.
- **Fila e caches.** Prioridades fuga, combate, preso, manada, aldeão e fundo. O scheduler reserva aproximadamente 3/4 do trabalho a urgências, assegura progresso normal e retoma buscas em fatias pequenas. Indexação de portais também consome unidades (até 8 portais por unidade); o limite é de trabalho, não garantia de tempo de parede. O cache guarda rota/contexto local, corredor e negativo provado; a identidade e revisão do snapshot isolam as vistas. Nada de reaproveitar negativos de buscas interrompidas. Capacidade e comprimentos são limitados; chaves densas vivem apenas no snapshot que as criou.
- **Edições.** `World::set` altera a colisão imediatamente e retorna evento sequencial. `Navigator::note_edit` invalida a geometria do chunk tocado e as arestas cujo halo de dois blocos pode ser afetado. `flush` tem cota de chunks, reconstrói apenas as partes sujas e republica uma visão inteira imutável. A montagem final do snapshot é global, não fatiada. Nós dos chunks geométricos alterados recebem nova geração; nós distantes preservam a sua. Eventos devem chegar exatamente na ordem das revisões. Em atraso de publicação, a rota pode sugerir o caminho anterior; só os blocos vivos decidem o movimento.
- **Física e steering.** AABB varrida com gravidade, deslizamento, degrau, salto, queda, vadear/nadar. Rolagem física limitada valida mudanças de altura na construção de arestas; diagonais exigem varredura e apoio. Física a 60 Hz e steering nominal a 20 Hz, reduzido a 10 Hz na bancada. O steering considera até 7 direções, progressão monotônica por waypoint, até 8 vizinhos, memória do lado de desvio e a opção de esperar. Recuperação de preso sugere tentativa local em 0,5 s, nova rota em 1,5 s, busca local em 3 s e espera confinada a partir de 8 s. Não ejeta corpo: uma edição já sobreposta ao corpo gera `embedded`, zera o movimento e exige tratamento do motor.
- **Manada, percepção e LOD.** Líder é fonte de rota; seguidores recebem separação/coesão e só pedem sua própria rota após perder o corredor. A passagem tem reserva direcional e lotes alternados; quem sai fisicamente libera a vaga. Propriedade não comprovada para passagens sem área de espera ou fluxo arbitrário. O spatial hash limita candidatos, FOV e distância vêm antes dos raios DDA, e o teto tem resultado explícito de orçamento. DDA inspirado em [Amanatides e Woo](https://www.eecs.yorku.ca/~amana/research/grid.pdf); cada célula candidata testa as formas dos blocos. Audição e olfato são sinais discretos com alcance e validade, sem difusão. LOD limita 48 completos, 80 reduzidos e 128 abstratos, com histerese e prioridade para interação/combate/visibilidade; não escreve posição, não recria o corpo e não autoriza saídas de cercado. Abstrato ficou sem deslocamento na bancada. Movimento ecológico abstrato por corredores ainda precisa do integrador.

### Perfis iniciais

Unidades: largura/altura/degrau/salto/queda em blocos, velocidade em blocos/s, profundidade em voxels de água e penalidade de água adimensional. São parâmetros do laboratório, não dimensões dos modelos do Minecraft.

| Perfil | Largura | Altura | Degrau | Salto | Queda | Vadeia | Nada | Custo água | Velocidade |
|---|---:|---:|---:|---:|---:|---:|---|---:|---:|
| Ovelha | 0,66 | 1,24 | 0,52 | 1,05 | 1,80 | 1 | não | 1,70 | 3,20 |
| Lobo | 0,53 | 0,93 | 0,55 | 1,16 | 2,20 | 1 | sim | 2,00 | 4,30 |
| Aldeão | 0,60 | 1,80 | 0,52 | 1,08 | 1,50 | 1 | não | 1,80 | 2,90 |
| Monstro | 0,72 | 1,83 | 0,50 | 1,04 | 2,30 | 1 | sim | 2,30 | 3,30 |
| Coelho | 0,33 | 0,48 | 0,48 | 1,23 | 1,70 | 0 | não | 2,80 | 3,50 |

Custo de aresta em segundos aproximados: distância horizontal/velocidade, penalidades para mudanças de nível, salto e água. Não substitui cronômetro de execução física ou custo individual de colisão.

## Matriz executada

**37 testes passaram** em release, mais um microbenchmark social executado separadamente. Clippy passou com avisos tratados como erros. Logs e CSVs em `resultados/`.

| Caso | Resultado observado |
|---|---|
| Valeta com única saída em degraus | Rota de 8 pontos, **130 ticks a 60 Hz (2,167 s)**. Máximo horizontal 0,05333 bloco/tick; desnível de 0,5 executado como degrau, sem teleporte ou interseção. |
| Armadilha por 120 s com LOD | **7.200 ticks**, 40 atribuições incluindo a inicial; Full/Reduced/Abstract: 2.520/2.340/2.340 ticks. Mesmo corpo, zero fuga, penetração ou excesso de velocidade. |
| Gargalo unidirecional | **12/12 em 70,817 s simulados**, 26.549 ticks-pessoa de espera programada, máximo 3.916 por animal; 0 interseções, 0 ticks involuntários em 4.215 ticks comandados. |
| Dois grupos opostos | **12/12 em 85,767 s**, 6 por lado. 28.292 ticks-pessoa de espera programada, máximo 4.717 por animal; 0 interseções, 0 ticks involuntários em 5.112 comandados. O teste usa uma vaga e estacionamento; **não é meta de vazão**. |
| Parede em rota ativa | Rota inicial com 17 pontos. Bloqueou no **primeiro tick físico**, antes do snapshot 20→23; 0 travessias. A busca seguinte provou que não havia passagem. |
| Rio e margem | Ovelha e lobo usaram ponte e vau de 1 voxel. Sem ponte no fundo, a ovelha ficou sem rota; lobo cruzou em **220 ticks** sem interseção. Na bacia sem margem de saída, nenhum nó de nado foi exposto. |
| Caverna sob superfície | 352 nós, 88 portais e 17 pontos na rota baixa. Zero conexão vertical falsa com o teto no mesmo X/Z. |
| Perseguição e cerca | Lobo avançou por 180 ticks, com tentativas de salto: **0 cruzamentos**. Nenhuma rota atravessava a cerca para alcançar a presa. |
| 48 fugas simultâneas | 48 destinos provisórios alcançáveis sob Dijkstra limitado e 48/48 rotas ponderadas completas até esses destinos; não significa que os 48 destinos sejam ótimos na área inteira. Todos os ticks respeitaram as 96 unidades de busca/indexação. Latências abaixo. |
| 256 agentes | 48/80/128 nos três LODs em 1.800 frames. Entre 128 agentes físicos, **76.800 ticks de movimento** e nenhum stall involuntário, teleporte ou interseção com voxel observado; 128 abstratos ficaram estacionários e retiveram identidade. |
| Diagonal/teto | Diagonal bloqueada; desvio de 7 nós. Lobo não recebeu aresta de salto vertical sob teto baixo. |
| 100 edições/s | **200 edições em 2 s simulados**, 20 lotes a 10 Hz, 40 reconstruções de geometria e 40 de chunks de arestas (dois perfis por chunk). P50 **11,47 ms/lote**, máximo **12,54 ms/lote**. Zero divergências da reconstrução integral e IDs distantes preservados. |
| Suporte removido | Gravidade no primeiro tick; piso real alcançado no tick 31, em y=1. |
| Propriedades | **47.458 arestas** auditadas, cinco perfis e cinco mundos; zero ilegais. **768 pares** contra Dijkstra independente (656 entre chunks), 752 alcançáveis e 16 impossibilidades corretas, nenhuma falsa impossibilidade. A* local igual ao ótimo até 0,001 s. Mesma seed reproduziu topologia e rotas. |
| Execução procedural | **192/192** rotas alcançáveis executadas por steering e corpo em 8 seeds e 2 perfis, 23.298 ticks, zero interseção/teleporte, **0/23.298** ticks em stall involuntário (parada consecutiva ≥0,5 s, excluindo fila programada). |

Os testes de invariantes sustentam ≥99% de sucesso nos pares alcançáveis e <1% de stall nas amostras medidas. A enumeração de arestas reexecuta a mesma regra geométrica; não constitui outro motor de colisão independente. Os replays de 192 rotas, a validação de AABB a cada tick e Dijkstra independente complementam esse teste. Não extrapolar para mapas gerados fora dos perfis/fixtures testados.

## CPU, fila e memória

Ambiente: **Linux x86-64, AMD EPYC 9V74 (VM), Rust/Cargo 1.85.1, release**. Uma rodada de 1.800 frames simulados a 180 Hz por tamanho, sem janela/render, sem reconstrução nem busca no mesmo laço de movimento. Mede física, steering, atualização de LOD, spatial hash e visão distribuída; não inclui IA completa ou colisões rígidas entre agentes. O P50 muito baixo corresponde aos frames nos quais nenhum desses subsistemas estava escalado.

| Carga | LOD completo/reduzido/abstrato | Média | P50 | P95 | P99 | Máximo |
|---|---:|---:|---:|---:|---:|---:|
| 48 | 48/0/0 | 0,017 ms | <0,001 | 0,070 | 0,131 | 0,386 |
| 96 | 48/48/0 | 0,030 ms | <0,001 | 0,158 | 0,237 | 0,425 |
| 256 | 48/80/128 | 0,040 ms | <0,001 | 0,234 | 0,329 | 0,600 |

Lote concorrente de 48 pedidos críticos ponderados + 48 pedidos hierárquicos normais. Trabalho contado em fatias de 96 unidades por tick. Drenar continuadamente sem dormir mede espera **de CPU em VM**; converter a quantidade de ticks para 180 Hz estima a **fila real se o jogo ofertar só uma fatia por frame**:

| Pedido | Parede drenando (P50 / P95 / P99) | A 180 Hz, uma fatia por frame (P50 / P95 / P99) |
|---|---:|---:|
| Crítico | 0,119 / 0,209 / 0,212 ms | 11,11 / 22,22 / 22,22 ms |
| Normal | 1,906 / 2,012 / 2,113 ms | 222,22 / 227,78 / 244,44 ms |

Foram 44 fatias, P99 de **0,082 ms/fatia**. Separadamente, a seleção Dijkstra dos 48 destinos provisórios somou **1,762 ms**, P99 **0,174 ms/chamada**. Fazê-la toda num mesmo frame é um pico evitável. Distribuir/retomar a seleção de alvos no worker antes de integrar. A fila normal de ~244 ms P99 nessa cadência pede prefetch, revisão de prioridades/cota e caminhos provisórios; não bloquear a thread de jogo esperando a resposta.

Em 12 chunks de terreno quase plano (um perfil), foram **3.072 nós**, **1.484 portais**, **731,6 KiB de snapshot** (58,9–60,3 KiB/chunk) e **1,56 MiB de payload do navegador** incluindo geometria e grafos filtrados. Mundo voxel de teste separado: **774,2 KiB**. Payload de corpos+rotas: 48,1 / 96,2 / 256,5 KiB para 48/96/256 agentes. São capacidades medidas e convertidas em bytes de payload, sem RSS, overhead completo de mapas/alocador ou picos por retenção de vários snapshots. No microbenchmark só de percepção/índice/LOD, P99 **0,017/0,028/0,039 ms** e payload de índice+LOD **3.744/6.816/14.976 B**. Construção inicial do mapa de bancada: **23,04 ms**. Não comparado com AMD Ryzen 5 5600H, GTX 1650 ou outro SO.

## Falhas encontradas e o que não passou

- Uma aresta entre os cantos de dois voxels precisa de mais que vizinhança X/Z. Varredura contínua e suporte no meio desautorizam a quina. Altura de salto da integração discreta foi corrigida para não superar o perfil; caso com teto baixo e caso de ápice são testados.
- Colisão contra o snapshot antigo não basta: a parede é efetiva pelo mundo vivo no próximo tick. A invalidação dos caches usa identidade e revisão; um pedido antigo vira cancelamento para reprojetar, não prova negativa. O índice de portais, inicialmente custo não cobrado no primeiro pedido, passou a consumir a cota do scheduler.
- **Rotas hierárquicas não ótimas:** 165/752 passaram de 0,001 s acima do custo ótimo; pior razão **1,672×**. Conectividade passou. Para trajetos sensíveis, usar A* fino ou testar matriz sob demanda de custos dirigidos entre portais, sem validar a alternativa só pelo número de expansões.
- **Picos e metas de frame:** o máximo de movimento a 256 excedeu 0,45 ms, referência inicial da frente de navegação; edição em lote e seleção de fuga em massa também não cabem nesse orçamento se síncronas. Separar worker não resolve por si o custo lateral de publicar/copiar. Medir aplicação de lotes no PC do David, preset fixo, sem reduzir a qualidade, e contar frames acima de 5,556 ms em vez de usar somente média ou P99.
- **Limites conhecidos:** fluxo de atores exige área de espera e reserva de gargalo explícita, sem solver rígido de colisão ator–ator. Não há saltos sobre vãos, pontes móveis, escadas orientadas, fluidos correntes, pathfinding em terreno descarregado, busca contínua de água por NPC ou simulação abstrata movendo manadas. Ensaio de HPA* não cobre todo relevo real. Determinismo testado no mesmo binário/ambiente; nenhum contrato bit a bit entre arquiteturas.

## Contrato para o Muse

1. **Voxel e edição:** fornecer `World::block/shapes` reais, bounds e disponibilidade de chunks, sinalizar todo `Edit` em ordem e alimentar `Navigator::note_edit`. Mandar para o worker um estado consistente ou COW da revisão. Fazer colisão no dado vivo e nunca prometer caminho em chunk ausente. Remoção/staging de chunks, bioma, custos sazonais e corredores ecológicos por espécie são adaptadores do jogo; não criar aresta só porque regiões ecológicas encostam.
2. **Projeção:** guardar IDs de entidades persistentes e `SurfaceId` composto, reprojetar pedidos ao mudar revisão, preservar estado de movimento e confinamento nos LODs. Precisa mapear cercados/portais reais e confirmar saída de nado no corredor atual. LOD não altera território, estado ecológico ou autoridade de colisão.
3. **Threads e frequência:** física 60 Hz com passo fixo, steering 20 Hz completo e 10 Hz reduzido, visão distribuída (6 Hz no completo da bancada), LOD em torno de 6–10 Hz, lote de geometria a 10 Hz quando sujo. Usar scheduler por perfil/snapshot sob um árbitro global, porque hoje uma instância só aceita uma vista ativa. Para `Partial`, usar prefixo válido e reenfileirar; para `BudgetExceeded`, manter intenção segura e retentar; para prova negativa válida, reavaliar quando houver revisão relevante.
4. **Orçamento inicial proposto, não certificado:** 0 GPU/VRAM deste núcleo. Reservar **até 0,45 ms/frame na thread principal para navegação/movimento**, com alvo de **≤0,05 ms/frame** da aplicação de resultados e eventos, já incluído no total. Buscar/reconstruir em workers, sem ler snapshot em mutação nem mudar qualidade visual. A memória hoje deve ser contabilizada para todas as vistas, cache e dupla publicação; começar com teto configurável de **64 MiB de navegação**, não tratado como medido. Confirmar cenário de 48 fugas, 256 entidades, fronteiras/água/cavernas e 100 edições/s na máquina-alvo, verificando CPU/GPU e pacing. Só ativar a integração normal depois de bater os 180 FPS com o preset acordado.
