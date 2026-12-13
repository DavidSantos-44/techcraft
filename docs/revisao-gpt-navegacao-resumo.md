# Revisão GPT de navegação — resumo do Muse (2026-12-13)

Fonte: conversa compartilhada pelo David (Tarefa 5 do pacote-gpt-2.md).
Resumo em palavras próprias, para a frente de navegação/IA (base do
ecossistema).

## Princípio central
Separar navegação (por onde passa), comportamento (para onde e por quê)
e movimento (executar com colisão). A rota sugere; o controlador físico
é a autoridade final. Grafo deriva das capacidades reais do corpo:
se a cerca bloqueia o corpo, bloqueia a aresta; parede colocada agora
bloqueia na física antes de o grafo atualizar.

## Grafo
- Superfícies caminháveis esparsas, multicamada na mesma coluna X/Z
  (caverna sob ponte, telhado, andares) — heightmap não resolve.
- Três níveis: superfícies → regiões conectadas no chunk → portais
  entre chunks (HPA*), com caminho interno comprovado entre portais.
- Grafo geométrico único filtrado por perfil de locomoção da espécie
  (largura, altura, degrau, salto, queda segura, água); aresta
  impossível não existe, não custa caro. Custo ≈ tempo/esforço.
- Atualização incremental por região suja com snapshots versionados e
  IDs com geração; agrupar alterações, publicar em ~100 ms, só
  replanejar rotas afetadas.

## Busca
- A* local, HPA* entre chunks, weighted A* em fuga, Dijkstra limitado
  para saída/segurança. Resultado explícito: completo, parcial,
  inalcançável provado, orçamento estourado — nunca confundir os dois
  últimos (predador desistindo cedo).
- Scheduler central com prioridades (fuga > combate > preso > manada >
  aldeão > fundo), buscas interrompíveis em lotes, reserva para
  emergência, caches de corredor/local/negativo com revisão do mundo.
- Recuperação de preso em escada de tempo; armadilha legítima do
  jogador continua prendendo, sem teletransporte nem salto mágico.

## Movimento e manada
- Frequências desacopladas do render: física 60 Hz, steering 20–30 Hz,
  comportamento 5–10 Hz, percepção 4–10 Hz, interpolação visual.
- Steering por amostragem de direções candidatas com custo (desvio,
  colisão, vizinhos, giro, corredor), memória do lado de desvio contra
  tremedeira, progresso monotônico de waypoint, esperar é opção válida.
- Líder lógico planeja; seguidores mantêm separação/coesão e só pedem
  rota própria se perderem o corredor. Gargalo com reserva de passagem
  por direção. Spatial hash, no máximo ~8 vizinhos avaliados.
- Fuga escolhe destino alcançável seguro (distância, oclusão, manada,
  tempo, risco), nunca só "corre para o lado oposto".
- Rio é custo, não proibição: vadear/ponte/nadar com margem de saída
  validada antes de entrar.

## Percepção e LOD
- Visão em funil: candidatos espaciais → distância/campo → raycast DDA
  só nos relevantes, com teto de raycasts. Herbívoro campo amplo,
  predador frontal.
- Audição por eventos com raio; olfato por rastros discretos com
  validade, sem difusão.
- LOD 0/1/2 (48 completos, 80 reduzidos, 128 abstratos) com histerese
  e promoção por visibilidade/combate/interação, não só distância;
  simulação abstrata respeita confinamento (cercado não vaza).

## Aldeão e testes
- FSM hierárquica com agenda e POIs com reserva (cama, trabalho,
  praça), variação individual de horário, destino alternativo quando o
  jogador destrói/bloqueia. Mesmo sistema dos animais.
- Headless com cenários adversariais numerados (valeta, armadilha,
  gargalo, parede durante rota, rio, superfícies sobrepostas, cerca,
  48 fugindo, alterações em massa), propriedades contra A* de
  referência, métricas com p95/p99 e zero travessia ilegal.
- Overlay de debug de navegação dentro do jogo desde cedo, mostrando
  por que o animal está parado.
- Orçamento: IA ~0,45 ms/frame médio na thread principal, buscas em
  workers com snapshots imutáveis, memória de navegação até ~64 MB.
