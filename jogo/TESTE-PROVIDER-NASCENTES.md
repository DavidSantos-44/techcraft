# Fixture de provider regional de nascentes (não jogo normal)

Base `355206f4`, perfil persistente de bancada verde. O cache puro
`RegionalTerrainCache` (cap 169, ganho release medido 33,81% para halos
adjacentes) é reutilizado; o índice da prova insuficiente (-13,48% contra
meta15%) **não** é promovido. Somente módulo de teste para provider.

## Decisão estrutural e limite

O provider deste experimento emprega **pares fixos horizontais** de tiles
5×5: `west = tile_x.div_euclid(2)*2`, mesma z. Uma decisão contém os
50 volumes dos dois tiles. Não escolher vizinho de acordo com a ordem
que o jogador visita. O par é admitido atomicamente, ou ambos publicam
apenas terreno puro. Um tile não pode retornar `Ready` enquanto par está
pendente. Não há retrofit. `Veto` é resultado determinístico de geometria,
seam, limite de ticks ou divergência real; falha de identidade, codec,
worker ou cancelamento não vira veto. A fixture só retém um par terminal
(e o pode recalcular), um job em voo, leases com world_id/seed/época/serial embutido também no resultado.
Terminal incompleto, duplicado ou de outra instância é rejeitado mesmo
que o envelope externo tenha a lease vigente.

**Limitação importante:** dois pares distintos (incluindo fronteira Z,
diagonal e x ímpar/even) ainda não têm prova de composição. O desenho
não é distribuição global. Se a prova multi-tile real não admitir os
dois planos, registrar motivo sem replanejar boca artificialmente, não
reduzir exigência de corrente. Isso mantém piloto original isolado.

Cada worker gera 50 dependências iniciais, union 84 volumes 7×7 se houver
plano, depois 169 volumes 13×13 (cap de cache) para prova. Os dois centros
são fixos, 5 chunks apartados. 169 contém os dois halos e diagonais; o
prime frio é deslocado 4 chunks em Z, deixando os dois núcleos editados
fora dele. Até 12 tentativas de boca por tile (24 por par), no máximo 4
fontes e 2×(96+2) writes máximos previstos pelo solver. Até seis provas de chegada,
limite de 1.200 ticks após todas chegadas; 5×5 prime e até 144 chegadas
com cadência de 5 ticks. Não segura todos os mundos nem gera no frame.
Cap169 é retenção de terreno puro, não pico de RAM total: simulações
possuem dois Worlds próprios, 169 chunks cada, e planos temporários.
Provider conserva somente 50 Arcs depois do worker; fixture ensaia dois
workers sequencialmente, não a carga simultânea do Acer.

## Critério de pronto antes da execução

- Lease: pedido dos dois tiles deduplicado, outro par Busy, pendência
  sem publicar chunk, world/epoch velhos e serial obsoleto recusados,
  falha e cancelamento permitem nova prova (sem virar Veto); resposta
  incompleta ou duplicada não torna o par visível.
- Matriz fixa de dez seeds: as nove de referência +7 com duas ordens de
  pedido/worker; 0/5/7 ancorados no tile real `(2,0)` e 23 `(0,1)` já
  pesquisados; restantes no par canônico do spawn seco. Não criar boca,
  alterar spawn ou forçar sucesso. Pelo menos um caso deve ensaiar dois
  planos naturais; registrar quantos tiveram ambos admitidos. Se zero
  `Ready` com duas regiões, não afirmar integração de regiões.
- Para cada par, comparar terminal `Ready/Veto`, classes de veto,
  quantidade de planos/fontes, writes e 50 chunks integrais (IDs/luz/
  metadados/flags) nas duas ordens. Real `stage_surrounded_regions`, e
  comparação A/B de 169 chunks nos seis cenários (fresco e reaberto,
  normal e todos editados frios; ordem forward/reverse). `Veto` conserva
  chunks naturais, `Ready` só muda footprint, anel original imutável.
  Não relaxar pressão/corrente de água anterior, nem história por tick.
- Mundo controle editado e arquivo scratch DVXL de controle invariantes
  em cada seed. Tentativa de inserir chunk do provider em slot residente
  é rejeitada pelo `World::insert_generated_chunk`, sem sobrescrever.
- Números por caso: decisão, planos/fontes/writes, checks efetivas,
  geração pura/peak cap, duração worker forward/reverse em Windows
  release (não FPS). Compilar padrão sem feature.

O envelope SPR1 anterior é prova separada de identidade e persistência,
não se muda schema DVXL nem se grava decisão regional real nesta etapa.
