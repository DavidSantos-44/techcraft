# Próxima etapa: perfil regional persistente de nascentes

**Proposta, não implementação**. O piloto `eb7ec377` prepara apenas os
25 chunks iniciais do spawn normal. Não o converta em distribuição
infinita, nem use um segundo worker que modifique chunks já publicados.
A matriz desta frente não ativa recursos novos.

## Contrato de mundo

- `Legacy` continua exatamente como hoje, inclusive todos os saves existentes.
- Um futuro perfil `NaturalSpringsV1` é escolhido **uma vez na criação** do
  mundo. É dado do mundo, não variável de ambiente na reabertura. Nenhuma
  alteração do código/seed/escala de geração em revisões desse perfil; se a
  geração-base mudar, outro identificador de perfil, sem migração implícita.
- Identidade canônica: `(id_do_mundo, dimensão, seed_bits, versão_base,
  versão_solver, tile_x, tile_z)`. O índice tile do bloco usa divisão
  euclidiana dos chunks por 5 também nos negativos; centro fixo `5*t+2`.
  Planejador lê 5×5 puros, pode mudar somente 3×3 e não pode tapar vazamento.
  Não mistura este modo com o recorte móvel centrado no spawn do piloto.
- Veto geométrico é determinístico: número limitado de candidatas, ordem
  total (`-queda,Y,X,Z`), 1 ou 2 fontes, solver e limites de ticks fixos.
  Não há sorteios pela ordem de conclusão dos workers. Falha de execução,
  cancelamento, memória ou timeout de parede **não** vira resultado vazio.
  A região continua indisponível até nova tentativa ou erro explícito.

## Geração/streaming

1. `RegionProvider` recebe a chave imutável e deduplica jobs em voo. O
   terreno-base vem do gerador puro e versionado, incluindo rios e metadados;
   nunca dos chunks vivos. Cada job registra as 25 identidades canônicas
   (coords, seed, dimensão, versão, IDs de bloco e metadados relevantes).
   `Arc::ptr_eq` protege os handles durante o job; identidade persistente
   usa comparação exata de bytes/fingerprints versionados, não hash solto.
2. Para `NaturalSpringsV1` não entregue nenhum chunk daquele tile antes de
   um plano terminal. `Ready` contém o resultado imutável e o mapa de
   alterações; `Veto` contém somente terreno-base. Resultado atrasado de
   outro mundo/dimensão/época é descartado. Não aplicar proposta com
   revision/residence diferente e **nunca** reescrever uma edição do jogador.
3. Chunk puro de um tile é construído de `Ready` (ou base se Veto), com
   metadados legados intactos. Ao chegar ao `World`, segue exatamente
   `insert_generated_chunk` e os gatilhos normais de relight/fluido/mesh.
   Não notificar fonte de novo. Somente o dono do chunk publica sua coluna.
   Dependências de halo são leitura de base puro, não exigem carregar
   vizinhos vivos; dois tiles adjacentes podem preparar em paralelo.
4. Antes de tornar isso comportamento normal, portar a prova de chegada
   para a combinação real de múltiplos tiles adjacentes (atualmente só um
   plano). O anel externo intacto é necessário, mas por si só não prova
   invariância diante de correntes previamente existentes. Veto combinado
   tem que ser decisão puramente determinística para evitar dependência da
   ordem; se necessário ampliar o espaçamento dos núcleos ou reduzir o
   conjunto admissível de bocas. Não introduzir veto retroativo.
5. Todos os caminhos que materializam terreno precisam do único resolvedor:
   worker de streaming, prime do spawn, `World::ensure_chunk`, teleporte e
   retorno, acesso de mecânica síncrona, reabertura, reconstrução de mesh.
   Auditoria de chamadas antes do código; um caminho que usa `generate_chunk`
   direto pode gerar o terreno-base primeiro e quebrar a identidade.
6. Cache limitado por bytes, com deduplicação e descarte LRU de resultados
   puros, sem reter os 25+144 blocos de prova por tile. Cancelamento por época
   não impede refazer a prova na próxima requisição; sem trabalho no frame.
   Começar com um único job adicional, retornar métricas por fase e filas;
   só elevar paralelismo depois de aferir CPU/memória/latência. O piloto
   mede vários segundos por seed em VM, portanto repetir a prova inteira
   de 169 chunks para cada tile não é custo aceitável sem medida/caching.
   Separar prova estrutural que permite caminho rápido de admissão da
   validação extensa da bancada, sem remover critérios de segurança.

## Persistência e fronteira de edição

- Um chunk editado gravado com conteúdo final sempre tem precedência sobre
  qualquer geração pura; retirada da fonte com balde é edição permanente,
  jamais recriar nascente por recomputar o plano ao reabrir o save. Toda
  modificação do jogador, ticks de deriva e interações com vizinhos mantém
  as marcas de edição existentes. A prova de remoção no save precisa cobrir
  retorno durante drenagem, chunk frio e vizinho ainda não ativado.
- Perfil e versão-base devem ser gravados atomicamente com o save do mundo;
  decisão pura não precisa tabela infinita de tiles. Se resultado não for
  exatamente reproduzível por seed+versões, persistir a decisão antes de
  qualquer publicação (inclusive ausência); não deixe manifesto/snapshot
  divergir em crash. Chunks editados têm precedência. Versão desconhecida
  recusa leitura com erro claro; save anterior preservado. Não atribuir
  um número DVXL agora, pois há versões experimentais concorrentes.
- Não altere formato de save nesta frente. Primeira prova: provider em
  memória com snapshots falsos de perfil e bytes de chunks existentes;
  reconstituição determinística em novo processo. Segunda prova: envelope
  experimental em raiz descartável, crash recovery/rollback e equivalência
  byte a byte de `Legacy`. Só depois discutir integração no codec.

## Critério de pronto antes de ampliar integração

- Matriz fixa com seeds positivas e negativas; tile central, vizinhos,
  diagonais e recortes no rio/cachoeira de referência. Incluir casos sem
  nascente e `Veto`, não só sucessos. Comparar geração em ordem normal,
  reversa, aleatória fixa, cada chunk primeiro, workers duplicados e
  resultados atrasados. IDs, colunas de rio, perímetro de aquífero, vetores de
  água anterior, superfície/luz e histórico por tick iguais fora do plano.
- Teste App real: cria perfil isolado, caminha para outra região inédita,
  unload/reopen, remove fonte com balde, salva em drenagem, viaja de dimensão,
  retorna e confirma que o conteúdo editado vence a recomputação. Nenhum
  save legado muda; erro de worker não cria mundo parcialmente publicado.
- Medir geração-base, triagem, solver, admissão, cache hit/miss, P50/P95
  por tile, latência do streamer e pico/limite de RAM. Critério de frame e
  imagem só na tela do Acer, preset Bonito, 180 FPS; não confundir VM release
  com FPS. Se fase comprometer streaming, manter perfil experimental e
  priorizar prova estrutural/cache antes de aumentar distribuição.

## Primeiro resultado da matriz (Linux opt1)

Branch matriz, base eb7ec377, 9 seeds fixas: somente seed 0 admitida,
3 vetos `Current` (1, 5, 23, direção da água anterior) e 5
`NoContainedSpring` (123456789, -1, -7, mínimo i64 e seed da cachoeira).
Não é uma estimativa da distribuição vanilla. O veto de corrente é
importante: não promovemos nem normalizamos a água anterior para aceitar
mais regiões. Seed0: spawn (166,84,33), bocas (164,-5,60) e (170,-11,42)
em Y exibido; 93 writes, 6 provas. Worker 15,609 s (Linux opt1
em VM concorrida), recusas 0,116–0,763 s; admissão ocupa 13,859 s no
caso aceito. Nenhuma dessas medições é FPS.

Windows release run 50989824838/job 157417469048 (HEAD bec5315):
mesmos 1 admitido e 8 vetos, 93 writes e coordenadas idênticas.
Worker aceito 5,974 s: spawn 18,956 ms, base 109,715 ms,
solver 83,108 ms, halo 567,553 ms, provas 5186,853 ms;
vetos 86–704 ms, teste 24,68 s. Atenção: a primeira posição `Current`
relatada para seeds 1 e 23 difere Linux/Windows por iteração do
HashSet, mas a decisão de veto coincide. Em perfil persistente, testemunho
canônico precisa ser ordenado antes de usá-lo em chave/metadado.

### Auditoria inicial do ponto de entrada (base eb7ec377)

`jobs.rs::GenerationPool::with_profile` hoje recebe `(Dimension,u64,ChunkPos)`
e chama `EndCityWorkerPlan::generate_for`; retorno só etiqueta dimensão e
seed. `world.rs::ensure_chunk` chama o mesmo `generate_for` diretamente,
sem worker; `streaming.rs` tem dois pontos síncronos (`ensure_chunk`,
linhas 320 e 456 desta base), incluindo prime; `dimension.rs` também
materializa chunks numa área. O seam correto é um resolvedor comum,
separado de `EndCityWorkerPlan` (que só trata Final), com identidade/época
mais fortes. Para V1 a operação síncrona só pode materializar plano já
pronto; preparação de spawn/teleporte/load exige worker e resultado
antes de liberar jogador, e o streamer espera `Pending` (não gera base
para esconder atraso). `save.rs` linha 2828 é geração de migração
legada: continua exclusivamente Legacy, nunca V1. `World` já bloqueia
substituição por `insert_generated_chunk` quando posição residente;
a checagem adicional deve distinguir resultados de outra instância de
mundo mesmo com seed e dimensão iguais.

## Acesso seco de referência (Linux opt1)

96 posições naturais secas distintas com visão geométrica de água
descendente. A busca original não provou rota, pois revisitava a mesma
coluna e cortava degraus anteriores. Após verificar os pisos ancestrais
no A*, foi comprovado percurso de 140 passos, com 151 blocos escaváveis,
entre spawn (166,84,33) e ponto natural (165,-15,40), que vê a cascata
em (169,-14,42). Os dois blocos de altura ficaram livres e secos, todos
os pisos permanecem sólidos, os cortes foram simulados em cópia
descartável com a fila de fluidos até quiescência; os 93 writes da
nascente intactos. Não é teste de movimento físico App e não é atalho
de câmera; nada foi gravado. Coordenadas exibidas abaixo:

```text
[(166, 84, 33), (165, 84, 33), (164, 83, 33), (164, 83, 32), (164, 83, 31), (164, 82, 30), (164, 82, 29), (164, 81, 28), (163, 81, 28), (163, 81, 27), (163, 80, 26), (162, 80, 26), (162, 80, 25), (161, 79, 25), (160, 79, 25), (159, 79, 25), (158, 79, 25), (157, 79, 25), (156, 79, 25), (155, 78, 25), (155, 78, 24), (155, 78, 23), (155, 78, 22), (154, 77, 22), (154, 77, 21), (153, 77, 21), (152, 76, 21), (151, 75, 21), (151, 74, 22), (151, 73, 23), (151, 72, 24), (151, 71, 25), (151, 70, 26), (151, 69, 27), (152, 69, 27), (153, 68, 27), (154, 68, 27), (155, 67, 27), (156, 67, 27), (157, 67, 27), (158, 66, 27), (158, 65, 28), (159, 65, 28), (160, 64, 28), (160, 64, 29), (161, 63, 29), (161, 63, 30), (161, 63, 31), (161, 63, 32), (161, 63, 33), (161, 63, 34), (161, 63, 35), (161, 63, 36), (161, 63, 37), (161, 63, 38), (160, 63, 38), (159, 63, 38), (159, 63, 39), (159, 62, 40), (159, 61, 41), (159, 60, 42), (160, 59, 42), (161, 58, 42), (161, 57, 43), (160, 56, 43), (160, 55, 44), (160, 54, 45), (159, 53, 45), (159, 52, 46), (159, 51, 47), (159, 50, 48), (159, 49, 49), (159, 48, 50), (158, 47, 50), (158, 46, 49), (159, 45, 49), (159, 44, 50), (159, 43, 51), (160, 42, 51), (161, 41, 51), (162, 40, 51), (163, 39, 51), (163, 38, 52), (162, 37, 52), (162, 36, 53), (162, 35, 54), (161, 34, 54), (161, 33, 55), (160, 32, 55), (160, 31, 56), (159, 30, 56), (159, 29, 55), (160, 28, 55), (160, 27, 54), (161, 26, 54), (161, 25, 53), (161, 24, 52), (160, 23, 52), (159, 22, 52), (159, 21, 51), (159, 20, 50), (159, 19, 49), (158, 18, 49), (157, 17, 49), (156, 16, 49), (155, 15, 49), (155, 15, 48), (155, 15, 47), (155, 15, 46), (155, 15, 45), (155, 14, 44), (155, 13, 43), (155, 12, 42), (155, 11, 41), (155, 10, 40), (155, 9, 39), (154, 8, 39), (153, 7, 39), (152, 6, 39), (152, 5, 40), (153, 4, 40), (153, 3, 39), (153, 2, 38), (152, 1, 38), (152, 0, 39), (152, -1, 40), (153, -2, 40), (154, -3, 40), (155, -4, 40), (156, -5, 40), (157, -6, 40), (158, -7, 40), (159, -8, 40), (160, -9, 40), (161, -10, 40), (162, -11, 40), (163, -12, 40), (163, -13, 39), (164, -14, 39), (164, -14, 40), (165, -15, 40)]
```
