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
