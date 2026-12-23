# Spawn aquático: auditoria e oráculo QA (Java 1.21.1)
Base cardume/V102, sem alteração do spawn comum, entidades, mundo, schema, atlas, launcher ou G22. O oráculo não está conectado ao jogo: lê catálogo explícito, verifica critérios isolados e devolve resultados; não gera, agenda ou reserva peixes.

## Fonte e autorização
A instalação do Acer não estava conectada nesta execução. O client Java 1.21.1 do manifesto oficial foi conferido pelo SHA-1 30c73b1c5da787909b2f73340419fdf13b9def88 e lido como referência descartável. O exemplo QA lê o mesmo arquivo da instalação local do jogador, sem download automático ou fallback. Exige tamanho 26.836.906 e SHA-256 499f6897d1837516680f3114072d8106e11c9adcd933fe5cf051b551089b0c99, version.json id 1.21.1/world_version 3955/data 48, CRC e limites do leitor ZIP existente. Extrai em memória apenas 64 JSONs de bioma, version.json e tag de altura, sem salvar arquivos. O código não incorpora tabelas originais; o CI usa JSON sintético com pesos diferentes. Arquivos originais não entram no repositório/pacote/pipeline.

## Matriz verificada (fatos da referência, não JSON embutido)
Peso : min–max do grupo requisitado. 64 biomas, 13 positivos, 20 entradas; water_ambient possui somente estas quatro espécies e não há spawn_costs para elas.

| Biomas Java | Bacalhau | Salmão | Baiacu | Tropical |
|---|---|---|---|---|
| ocean, deep_ocean | 10 : 3–6 | — | — | — |
| cold_ocean, deep_cold_ocean | 15 : 3–6 | 15 : 1–5 | — | — |
| frozen_ocean, deep_frozen_ocean | — | 15 : 1–5 | — | — |
| lukewarm_ocean | 15 : 3–6 | — | 5 : 1–3 | 25 : 8–8 |
| deep_lukewarm_ocean | 8 : 3–6 | — | 5 : 1–3 | 25 : 8–8 |
| warm_ocean | — | — | 15 : 1–3 | 25 : 8–8 |
| river, frozen_river | — | 5 : 1–5 | — | — |
| lush_caves, mangrove_swamp | — | — | — | 25 : 8–8 |

Equivalência restrita: River do TechCraft é um rótulo de canal hidrológico, não a identidade Java exata. Para esta categoria apenas, river e frozen_river possuem a mesma sequência de entradas, pesos, grupos, e tag de altura; o oráculo oferece esse perfil se ambos continuarem idênticos na fonte. Não inventa equivalência térmica. Ocean/DeepOcean do motor são classificados só pela elevação, independente do clima; portanto não se pode confundir com ocean/deep_ocean Java. Warm/cold/frozen/lukewarm têm tabelas diferentes e não há rótulo discreto equivalente. Lake não tem bioma Java de lago; Jungle não é mangrove_swamp nem lush_caves. Os outros 12 rótulos locais são recusados pelo resolvedor de perfil.

## Regras de admissão isoladas (verificadas na implementação Java)
- SpawnPlacementTypes.IN_WATER: borda válida, fluido atual água e bloco acima não condutor. WaterAnimal.checkSurfaceWaterAnimalSpawnRules: Y entre seaLevel−13 e seaLevel inclusive, fluido abaixo água, bloco acima exatamente tipo água (inclui variantes de fluxo). TropicalFish usa a exceção de altura da tag allows_tropical_fish_spawns_at_any_height, cujo único membro é lush_caves. As quatro espécies usam heightmap MOTION_BLOCKING_NO_LEAVES. No oráculo a elevação é relativa ao SEA_LEVEL do motor (127), não desloca terreno/rios. Águas logadas em blocos ainda não suportadas: recusa conservadora, três células precisam ser residentes e água real.
- NaturalSpawner: spawn (x+.5,y,z+.5), jogador elegível mais próximo exige distância² >576 e natural fish não persistente ≤4096 (64). Spawn compartilhado usa centro do bloco (+.5 em três eixos), rejeita distância² <576. Mesmo chunk original ou isNaturalSpawningAllowed. Colisão/obstrução/ticket/borda exigem evidência explícita; ausentes recusam. Não toma chunk carregado do TechCraft por chunk Java elegível nem inventa seleção de espectador.
- MobCategory.WATER_AMBIENT: cap20, distância despawn64, noDespawnDistance32. NaturalSpawner.SpawnState: cap global inicial floor(20×spawnableChunkCount/289), contagem estritamente menor; cap local se ao menos um jogador elegível próximo tem contagem <20. Sem jogadores próximos, recusa. CreateState exclui entidades com persistência requerida/custom (incluindo peixes de balde). Aplique ao início da tentativa categoria/chunk, não limite artificialmente cada indivíduo do grupo ao cap: Java pode ultrapassar após o grupo. A seleção ponderada usa sorteio inteiro recebido, e tamanho requisitado dentro da faixa, sem inventar sequência RNG do Java.
- Ainda faltam: mapeamento discreto completo de biomas Java, contagem global/local real de todas as entidades elegíveis no scheduler, tickets/raio/regras de jogadores, seleção de posição/packs e collision/checkSpawnRules exatos, noActionTime / despawn natural completo, e relação persistência de peixe natural entre chunks. O bacalhau legado ainda usa heurística e tombstone; não foi alterado nem promovido como vanilla. Não habilita salmão, tropical ou baiacu naturais.

## Provas
Testes core sintéticos cobrem catálogo, ordem/pesos/grupos, recusa SHA/versão, classes indevidas, JSON malformado, 12 rótulos ambíguos, banda de 14 alturas, fluxo nas três células, exceção lush, chunk frio/dimensão errada, cap inicial/local, distância24/64 e spawn central, dados de contexto ausentes. O exemplo de auditoria lê o client oficial verificado no executor apenas para a prova, que é removido após leitura. O CI não obtém ou distribui client original e não executa spawn. Não comprova equivalência completa de scheduler, FPS ou visual no Acer.

Complemento auditado na etapa posterior do planner: as tags oficiais reduce_water_ambient_spawns e is_river (client e server) adicionam o mesmo veto de 98% na seleção ponderada para river e frozen_river. A equivalência de perfil agora exige também igualdade nessa tag. Veja QA-SALMAO-PLANNER-JAVA-1.21.1.md. O oráculo continua sem spawn.
