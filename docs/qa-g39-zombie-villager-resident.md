# QA G39 — aldeão zumbi residente, não promoção natural

Base exata b461ca936b4be66334b97feff569ab7cac5fc66b (árvore db97ae6769111a3a7a05014578a9fd770afab2f3).

## Por que não promover
- [Mojang: Abandoned Village](https://www.minecraft.net/en-us/article/abandoned-village) confirma aldeões zumbis persistentes, abrigo da luz solar, teias, musgo, portas e tochas ausentes e gatos. A fonte não fornece pesos, templates ou processadores jigsaw Java 1.21.1. Não há biblioteca local autorizada nesta sessão para obter esses dados.
- A implementação QA usa hash regional %50 e planta própria, remove todo vidro/portas/iluminação e converte alguns blocos por hash. VillageStyle inclui praia/selva e não distingue toda a distribuição vanilla. A distribuição regional candidata de 30%, terreno e 12 tentativas são próprias. Não provam a geração Java.
- A feature altera a geração de todos os mundos que a compilam (mesmo seed normal anterior) sem autorização/época por mundo. Gerar ao redor de chunks antigos pode combinar duas versões. Não ativar em Normal sem política de preservação e teste de migração.
- O ALZ1 é um envelope Overworld de IDs explícitos, não um carrier universal para zombies aldeões em dimensões distintas. O residente do iglu usa timer próprio de cura (120–240 s encurtados), hoje não serializado. O caminho QA cura instantaneamente; [Mojang: Golden Apple](https://www.minecraft.net/en-us/article/golden-apple) confirma uma espera de minutos. Precisamos do relógio Java1.21.1, estado de conversão e integração persistente, incluindo profissão, sem inventar parâmetros.
- IA de exposição solar e profissão já existe parcialmente, mas não é prova de shade goal, peso de templates, gatos, probabilidade por bioma nem estado de cura vanilla. Não há promoção de mundo natural nesta branch.

## Correção menor
Apenas residentes explícitos de ALZ1 com dados de aldeão passam de Zombie genérico para ZombieVillager nativo. Recupera o modelo existente com nariz/tile próprio, ID de entidade/progresso e despacho da tabela de loot nativa. Não altera atlas, IDs numéricos, estrutura, estado de profissão, mecânica de cura ou dados/arte. O marcador ALZ1 continua idêntico: o envelope lista precisamente quais Villagers internos são residentes infectados; nenhum registro novo é introduzido. O runtime aceita a representação legada (Zombie + dados profissionais). Mob sem dados de profissão/aldeão, inclusive iglu, não é inscrito no carrier. O timer nativo separado não inicia para residente QA e continua inalterado no iglu.

Gates: clique App, malha emitida real com tiles de rosto/corpo nativos, chave loot e avanço, save/reopen infectado e curado, ausência de débito sem fraqueza; comparação binária da representação legada com a nova, roundtrip igual e despacho de três tabelas/entidades usando **fixtures sintéticas apenas**, não tabelas originais. Sem nova prévia, sem promoção, sem validação visual Acer.
