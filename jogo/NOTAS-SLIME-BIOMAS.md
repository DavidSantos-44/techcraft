# Catálogo local de pesos de mobs por bioma

Auditoria factual temporária do servidor oficial 1.21.1, SHA1
59353fb40c36d304f2035d51e7d6e6baa98dc05c; verificado servidor/arquivo
interno sem áudio, arquivos temporários removidos. Foram encontradas 64
definições JSON de bioma, 448 linhas de monstros; a lista monster no
pântano contém duas linhas distintas para slime (pesos e grupos
diferentes). Não deduplicar a lista nem filtrar os mobs que ainda não
implementamos: a escolha ponderada deve preservar os intervalos reais.
Deep dark tem lista monster vazia, não se pode inventar spawn ali.

O candidato exige JAR local autorizado e ID de versão 1.21.1, escopo
somente version.json e data/minecraft/worldgen/biome/*.json, limite
por entrada/agregado, nome local/central e CRC. Identidade de bioma
e ordem das listas preservadas, campos de custo identificados; não
há tabelas ou arquivos Mojang distribuídos. Seleção de índice inteiro
com peso exato; sem reroll de entidade não registrada, que enviesaria
a frequência de slime. Fixture artificial cobre pesos, duplicatas,
grupos, lista vazia, custos, versão e corrupção. Nenhum carregamento
de JAR local do jogador em CI; não afirmar catálogo de instalação
real validado pela fixture sintética.

A seleção em contexto de estrutura (fortaleza etc.), campos de custo
de spawn, bioma 3D/geração natural, censo de carriers e scheduler
ainda precisam de integração. Não ativar spawn espontâneo só por
encontrar slime em uma lista. Não há mudança no perfil normal.
