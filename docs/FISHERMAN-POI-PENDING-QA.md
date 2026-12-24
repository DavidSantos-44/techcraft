# POI de pescador: etapa de infraestrutura
A documentação oficial [Block of the Week: Barrel](https://www.minecraft.net/en-us/article/block-week--barrel) confirma barris como estações de pescadores. A auditoria do Java 1.21.1 abaixo fecha a tabela de candidatos e a seleção padrão; ainda faltam representação do tipo de aldeão, variantes de barcos, encantamento exato da vara, trabalho e aparência local. Um timeout anterior foi resolvido nesta auditoria. Não há uma tabela inventada nem assets/distribuição.

As seis orientações de barril são classificadas como candidato pendente, sem ID de profissão ativa ou save. A identidade lógica da estação agora usa a mesma classificação para manter uma reivindicação, buscar uma nova e repor ofertas. Os quatro ofícios existentes permanecem os únicos elegíveis e seus IDs e estoques não mudam. Teste verifica todos os 65.536 BlockIds, seis estados de barril, aquisição de estação válida e recusa de repor o estoque de um fazendeiro sem sua estação real. A profissão só poderá ser habilitada depois da comprovação da tabela original.

## Auditoria factual (Java 1.21.1 padrão, sem rebalanceamento experimental)
Fonte [Mojang manifesto de versão](https://piston-meta.mojang.com/v1/packages/467f556e32880aa59b8eb2d209e83d96202cf94a/1.21.1.json): server sha1 59353fb40c36d304f2035d51e7d6e6baa98dc05c, mappings sha1 03f8985492bda0afc0898465341eb0acef35f570. Ambos verificados e analisados em RAM; nenhum byte de classe/asset/áudio foi gravado ou incorporado. VillagerProfession.FISHERMAN registra PoiTypes.FISHERMAN; documentação oficial confirma barrel.

| Nível | Entrada A | Entrada B | Saída | Usos máximos | XP aldeão | Mult. |
|---|---|---|---|---:|---:|---:|
| 1 | 20 string | — | 1 emerald | 16 | 2 | .05 |
| 1 | 10 coal | — | 1 emerald | 16 | 2 | .05 |
| 1 | 1 emerald | 6 cod | 6 cooked_cod | 16 | 1 | .05 |
| 1 | 3 emerald | — | 1 cod_bucket | 16 | 1 | .05 |
| 2 | 15 cod | — | 1 emerald | 16 | 10 | .05 |
| 2 | 1 emerald | 6 salmon | 6 cooked_salmon | 16 | 5 | .05 |
| 2 | 2 emerald | — | 1 campfire | 12 | 5 | .05 |
| 3 | 13 salmon | — | 1 emerald | 16 | 20 | .05 |
| 3 | 8–22 emerald (base 3 + roll 5–19) | — | 1 fishing_rod encantada | 3 | 10 | .20 |
| 4 | 6 tropical_fish | — | 1 emerald | 12 | 30 | .05 |
| 5 | 4 pufferfish | — | 1 emerald | 12 | 30 | .05 |
| 5 | 1 barco conforme VillagerType | — | 1 emerald | 12 | 30 | .05 |

A ordem de entrada A/B das duas ofertas de cozimento foi conferida no construtor real de MerchantOffer de ItemsAndEmeraldsToItems, não inferida de tabela externa. O multiplicador é o campo base do preço, não uma afirmação de descontos/demanda. Campfire usa o construtor abreviado ItemsForEmeralds, cujo default de maxUses é 12. EnchantedItemForEmeralds sorteia nível de encantamento 5+nextInt(15); preço min(64,3+nível); a escolha e componentes do encantamento efetivo exigem a pipeline Java e não foram auditados nesta frente.

Barco por tipo de aldeão (não por centro de vila ou bioma atual): plains oak; taiga/snow spruce; desert/jungle jungle; savanna acacia; swamp dark_oak. Custo 1, saída 1 emerald. O constructor exige que todos os tipos registrados estejam no mapa; sem tipo representado não pode substituir por oak.

Seleção: Villager.updateTrades procura candidatos do nível atual e chama addOffersFromItemListings com limite 2. AbstractVillager copia a lista, sorteia índice uniforme nextInt(tamanho), remove o candidato escolhido antes de materializar oferta, acrescenta se não nula; cada tentativa conta para o limite. Ordem é a ordenação sorteada, sem reposição. N1: 2 de 4; N2: 2 de 3; N3: 2 de 2; N4: 1 de 1; N5: 2 de 2. Até 9 ofertas acumuladas, não 12. Não alegamos a sequência do RNG da Java sem portar a fonte de aleatoriedade e o estado correspondente. A flag experimental de rebalanceamento pode selecionar outro catálogo e não está nesta certificação.

### Bloqueios para registro
- A branch atual representa os quatro ofícios legados; usa lista/estoque estático por profissão, não seleção persistente por aldeão. ItemId/Registro já representam string, coal, cod, cooked_cod, cod_bucket, salmon, cooked_salmon, campfire, fishing_rod, tropical_fish, pufferfish, emerald. Apenas oak_boat está representado no item registry dessa branch; não substituir as demais variantes. O tipo do aldeão deve sobreviver a save/reopen; não inferir do bioma/plano atual. A vara precisa dos encantamentos efetivamente sorteados, custo correlacionado e metadados exatos, sem downgrade silencioso.
- Não ativar somente ofertas representadas, pois mudaria as probabilidades e o estoque. FishermanPending continua pendente, o enum de 4 profissões e seus IDs/save permanecem intactos. Esta auditoria é documentação factual, não módulo de comércio, não release e não claim de paridade do comportamento de trabalho ou aparência.
