# End exterior: geração sob demanda (QA)
A base atual usa exatamente oito ilhas externas com raio fixo por seed;
o perfil de navio ECP5 planeja uma única cidade/navio. Isso não resolve
a reprovação do David sobre a exploração procedural. O candidato é
um passo de infraestrutura, não a conclusão.

A Mojang descreve as ilhas externas a aproximadamente mil blocos de
separação e cidades nas ilhas grandes, não nas pequenas:
- [Small End Islands](https://www.minecraft.net/zh-hans/article/small-end-islands)
- [End Highlands](https://www.minecraft.net/en-us/article/around-block--end-highlands)
- [Java 1.21.1 EndIslands density API (Yarn)](https://maven.fabricmc.net/docs/yarn-1.21.1%2Bbuild.3/net/minecraft/world/gen/densityfunction/DensityFunctionTypes.EndIslands.html)
Esses materiais não estabelecem o algoritmo Java inteiro. A implementação
é uma arquitetura original de teste: células determinísticas por coordenada,
máximo 9 consultas por chunk, ilhas grandes/pequenas, vazios, coro só no núcleo
das grandes. A ilha/arena central continua byte-a-byte igual à geometria anterior.
O gateway teste reaproveita a entrada interna e procura uma ilha grande dentro
de um limite fixo; valida piso/colisão nativos e volta. Não é o algoritmo exato
de busca Java. Os baús/élitros de pedestais antigos não aparecem no candidato.

Escopo estritamente técnico: feature opcional e construtor de plano somente
em testes; worker real e geração síncrona do World usam o mesmo plano. Chunks
editados vencem resultados atrasados. O codec ECP antigo recusa o plano QA;
sem normal, pacote, save pessoal ou navegação automática. A seguir: catálogo
local das cidades em regiões grandes, perfil persistente separado e auditoria
da função de densidade exata Java em instalação autorizada.

## Catálogo de regiões
O leitor usa exclusivamente o JSON local
`data/minecraft/worldgen/structure_set/end_cities.json` dentro do JAR
selecionado, exige um único end_city, random_spread, spacing > separation,
salt e spread type; recusa duplicação, campos desconhecidos e extensão
ou entrada inválida. Dados sintéticos da bancada não são os valores Java.
A aritmética linear/triangular e o algoritmo matemático de Random são
testados com seed explícita. A transformação seed do mundo -> seed da
região Minecraft ainda não foi provada; nenhuma alegação de sequência Java.
Referências: [RandomSpreadStructurePlacement 1.21.1](https://maven.fabricmc.net/docs/yarn-1.21.1%2Bbuild.3/net/minecraft/world/gen/chunk/placement/RandomSpreadStructurePlacement.html),
[JDK Random](https://docs.oracle.com/en/java/javase/21/docs/api/java.base/java/util/Random.html).
As fundações no chunk candidato exigem todas as colunas em highland,
variação vertical <=2 e excluem gateway. 84/529 candidatos sintéticos
aceitos no teste local, 445 recusados; sem cidade já estampada.

## Índice de cidades independentes (QA nativo)
Dois planos resolvidos de peças sintéticas explicitamente separadas por
região foram carimbados no fornecimento real de chunks. Fundamentos
verificados, dois frames com retirada única e quatro tesouros nativos;
ordem dos workers não duplica o item. O plano combinado limita número de
regiões e marcadores, recusa compartilhamento de chunk entre cidades e
o codec ECP antigo. Ainda não contém o algoritmo Java de composição,
geração preguiçosa de infinitas cidades, nem persistência normal.

## Perfil explícito de teste EAP1
O codec dedicado salva os planos resolvidos com seed, ordenação canônica,
limites, CRC e suportes/baús reais. O leitor ECP1–5 recusa EAP1; o leitor
QA recusa ECP (inclusive tag trocada com CRC válido), seed divergente,
truncamento e apoio de frame adulterado. Reabertura explícita do arquivo
nativo preserva edições e dois frames já esvaziados. O perfil é técnico,
separado do save comum: falta vinculá-lo atomicamente à sessão e ao
catálogo local; não há promoção normal, nem promessa de algoritmo Java.

## Arquivo descartável EAW1
Um único envelope específico de QA contém o EAP1 e o arquivo nativo,
com comprimentos limitados e CRC; o leitor comum recusa o tipo.
Criação exclusiva, reabertura e substituição atômica dentro de pasta
descartável. A sessão retém apenas SHA-256/tamanho do arquivo anterior
(além do plano), e a verificação usa leitura incremental de 16 KiB.
Sessões antigas, seed trocada e corrupção não sobrescrevem o destino.
Duas reaberturas preservam edições e retirada dos dois élitros. Não é
um save normal nem um perfil de streaming ilimitado.

## Seed do mundo e consulta limitada de regiões
A documentação [Yarn 1.21.1 ChunkRandom#setRegionSeed](https://maven.fabricmc.net/docs/yarn-1.21.1%2Bbuild.3/net/minecraft/util/math/random/ChunkRandom.html#setRegionSeed(long,int,int,int))
estabelece coordenadas da região e uso dos 48 bits baixos. Os coeficientes
da transformação são corroborados pelo código independente
[Cubiomes finders.h](https://github.com/Cubitect/cubiomes/blob/master/finders.h)
(`getLargeStructureChunkInRegion`). Implementação própria, sem importar
o programa. Os parâmetros da estrutura continuam vindo só do catálogo local.
A prova com JDK Random 21 compara 14.112 vetores sintéticos, coordenadas
negativas, seeds de 64 bits e salts variados. Consulta limitada a 81
regiões por chunk e alcance fornecido pelo futuro layout, conferida com
enumeração mais ampla. A seed base do mundo é distinta da seed de terreno
do TechCraft. Isso comprova a aritmética de posicionamento candidata,
não a paridade da densidade, bioma, altura ou disposição de peças Java.

## Composição variável (sem carimbar ainda)
A bancada de composição é Rust próprio, com dados de dimensões fornecidos
pelo catálogo local, pivô/rotações e transações de cada ramificação. RNG
JDK, altura relativa, interseções ordenadas, limite de profundidade/peças
e no máximo um navio por plano. A referência independente de geometria
é [Cubiomes e61f90580](https://github.com/Cubitect/cubiomes/tree/e61f90580cbdd883214a8054670dacae655e59c0)
(MIT, apenas ferramenta externa de comparação; não é distribuída nem
vinculada ao jogo). A comparação local verificou todos os 3.740 registros
ordenados e caixas em 64 casos (37 navios, 27 sem navio). O CI usa apenas
64 hashes de saída numérica, sem código de terceiros ou assets vinculados.
Não é prova de Java 1.21.1 direto; falta o catálogo autorizado real, a
altura/rotação de fundação, regras de sobreposição e carimbo nativo.

## Transformação do pivô para terreno e chunks nativos
A candidata região-seed é mantida; a fundação verifica o retângulo no
pivô original e recusa vazios, ilhas pequenas, altura irregular e passagem
bloqueada, sem deslocar a cidade para outra ilha. As dimensões e rotações
são tomadas das peças compiladas; catálogos incompletos, pendências sem
descritor de banner e regras de sobreposição desconhecidas são recusados.
A política de ar é parâmetro explícito (fixture sintética), ainda precisa
de auditoria Java local antes da ativação. Duas regiões aceitaram uma cidade
com navio e outra sem; marcadores reais sintéticos do navio e cidade
usam o worker nativo e o arquivo EAP1, sem blocos de apoio artificiais,
com remoção única de élitros e saque de teste preservado na reabertura.

## Índice de regiões sob demanda (candidato isolado)
Catálogo imutável compartilhado, resolução por seed base/posição, consulta
local de até 81 regiões e cache LRU de até 128 entradas positivas ou
negativas, orçamento lógico de 24 MiB (não é medição RSS). Inicialização
single-flight por entrada viva. Evicção não altera os blocos gerados;
recebimentos concorrentes reusam plano. Duas regiões distantes foram
descobertas novamente após evicção e inseridas no World nativo. Sobreposição
de donos no mesmo chunk é recusada explicitamente, não resolvida por
precedência inventada. Ainda não existe ligação desse cache ao save,
GenerationPool normal ou menu; falta política Java e catálogo local real.

## Auditoria direta Java 1.21.1 (supersede a aproximação independente)
Servidor dedicado de referência, versão 1.21.1, obtido pelo manifesto
oficial Mojang e verificado SHA-1 `59353fb40c36d304f2035d51e7d6e6baa98dc05c`.
Executou somente classes de geração em Java local com peças vazias de
dimensões sintéticas: nenhum servidor iniciado, nenhum recurso distribuído.
O arquivo de referência não integra o produto. A aritmética da seed regional
também foi confirmada no método oficial. Encontradas diferenças na referência
independente: Java prende a ponte ao piso intermediário selecionado, e o
final da ponte permanece no último segmento (não no pivô distante do navio).
A política de incluir ar foi verificada diretamente: segundo/terceiro piso e
telhado secundário não incluem ar; demais peças utilizadas incluem.
Candidato Java corrigido coincide em 256 casos, 14.259 peças/caixas/rotações
ordenadas e política de ar, 142 com navio e 114 sem. Apenas hashes de
resultados numéricos em CI; a matriz anterior fica como regressão independente.
Com o catálogo real local de 20 peças na mesma versão, foram preparados dois
planos independentes, 18 chunks pelo worker, 8 baús e uma moldura apoiada.
A união ultrapassava o limite agregado anterior, então mantivemos os limites.
A prova do catálogo real é ignorada no CI sem o JAR autorizado.
Ainda não é paridade de terreno End, save procedural normal ou aprovação visual.

## Densidade de ilhas e seleção de bioma oficiais (candidato escalar)
O primeiro componente de terreno agora tem implementação Rust própria
da função EndIslandDensityFunction do Java 1.21.1: avanço inicial do RNG,
permutação Simplex 2D, inteiros com overflow Java, precisão f32 e limites.
A seleção de bioma usa quart/section center, distância da ilha central,
limiares oficiais e barrens para NaN. Comparação direta com classes da
referência oficial: 6.728 valores de densidade bit-exatos (864 NaN do
Java longe da origem) e 5.832 rótulos de bioma nos cinco tipos. Testes CI
guardam somente hashes numéricos. Memoização por chunk reduz 3.840
amostras a 102 computações, máximo nove por chunk, resultados idênticos.
Valores terminais saturados/NaN pulam os vizinhos sem mudar semântica.
Ainda falta o restante do NoiseRouter/interpolação vertical, carimbo
de terreno e integração à geração normal do End.

## Terreno-base Java do End: colunas e grade de chunks
Old blended noise legado, 40 octaves Perlin, escalas/fatores do End,
slide vertical e interpolação de densidade implementados em Rust.
Comparação direta com classes oficiais Java 1.21.1: 3.200 valores de
blended bit-exatos e 676 colunas de 128 blocos (296 sólidas, 380 vazias,
11.845 blocos sólidos), máscaras exatamente iguais. Sem arquivos
originais incluídos; o CI compara hashes de saída numérica. A grade
local 3×3×33 compartilha os 297 pontos de ruído do chunk em vez de
33.792 chamadas independentes das suas 256 colunas, e guarda a
ocupação numa máscara de 4 KiB; 12 chunks comparados com cada coluna.
Isso é terreno-base, não inclui plantas, estruturas, dragão/gateways ou
tradução vertical para o mundo existente do TechCraft. Nenhuma mudança
ao gerador normal até a integração isolada ser concluída.

## Worker nativo com terreno-base Java
Perfil isolado vincula seed base ao End derivado e reutiliza o sampler por
Arc. As colunas Java de y=0..127 são traduzidas +96, exclusivamente para
manter a referência vertical da arena central aprovada (topo legado 160).
Três chunks centrais continuam idênticos ao anterior, incluindo luz;
oito antigas ilhas fixas ficam no vazio correto. Outros nove chunks
conferidos contra máscaras exatas (sete sólidos, dois vazios), três workers,
edição tardia preservada e seed incompatível voltando ao legado. O codec
EAP1 e o leitor antigo recusam este perfil diferente. Não há coros/loot
inventados. Ainda falta fundação e cidade nesta geometria, gateway real,
novo codec/sessão e teste de tela.

## Posição e bioma da cidade Java 1.21.1
O método direto da estrutura escolhe a rotação pelo RNG do chunk, consulta
quatro alturas nos cantos rotacionados ±5 a partir do pivô local (7,7),
aceita mínimo de 60 e filtra pelo bioma End Highlands ou End Midlands.
A composição anterior validada com âncora sintética (8,8) continua como
prova isolada; a conexão nova exige a âncora verdadeira (7,7,y).
Comparação oficial 784 casos: 55 passaram altura, 40 bioma; rotações e
âncoras (ou recusa) exatas. CI guarda somente hashes de números, sem
recursos da referência. Nada de procurar outro solo ou preencher fundação.

### Native Java-position city carrier (isolated)
Candidate region, exact four-height/biome gate and ordered Java layout now
feed the native chunk workers using the actual Java outer terrain profile.
No synthetic foundation or relocation, legacy fixed islands/rewards or EAP1
codec acceptance. Geometry is translated +96 vertically to preserve the old
central arena. Accepted but unsupported layouts are explicit errors, not
negative cache entries: remaining height/marker/template limits are real
blockers, not evidence that all cities generate. Synthetic catalog and local
authorized catalog checks independently exercise ship/no-ship pairs, native
chests, supported frames, deterministic replay and out-of-order workers.
No bundled Java material. No production streaming/save or gateway claim.

### Remove the vertical compatibility translation (supersedes +96)
The former isolated profile rejected otherwise legal tall cities because
translating outer islands and layouts by +96 crossed the 256-block ceiling.
The central arena is separated by the void and does not need the outer
islands at its Y. Use original Java Y for procedural outer terrain and
cities, while retaining the exact central chunk bytes. This restores the
formerly clipped candidate layouts without raising the engine's height
or moving a city. Explicit typed errors still distinguish unsupported
catalog, geometry, bounds, protected center and markers from true absence.
Gateway destination selection must use the actual outer terrain Y.

### Dynamic native Java region resolver
The bounded region index supports the unshifted Java terrain profile and
shares its immutable sampler. True absence and unsupported-layout errors
are distinct cache results. Native chunk requests resolve their regional
owner as needed, and non-city chunks use the Java terrain, not synthetic
islands. Four concurrent cold requests build a single live entry. Evict
160 regions and compare exact replay of four chunk probes from two cities.
Synthetic and authorized local catalog audits show 16/144 and 15/145
positive/negative regions with no unsupported results respectively. The
24 MiB logical budget is not a measured process RSS or Acer FPS.
Still isolated from the ordinary App and save.

### Fallible stream and sparse sentry ledger
A separate typed session now requests native region chunks on three
workers with 16 outstanding jobs, rejects duplicate and foreign-session
answers, and preserves resident edits on a late result. The old 32-guard
legacy save limit was a real blocker: two authorized local catalog cities
contained 63 planned sentries (the earliest plan/registration truncated
them). The isolated profile removes per-plan truncation and stores visited
sentry records in a separate canonical ESL1 ledger: 512 active / 65,536
total defensive caps, including dead and dormant records; old save cap
remains exactly 32. Rebinding uses actual region ownership to reject
CRC-correct forged markers. Synthetic 180 guards and real 63 exercise
streaming, dormant unload/reload, killed guard never respawns, native
chest and collected elytra survive reopen. The test strips guards from the
legacy inner state and rebinds ledger explicitly; disk envelope and
ordinary App integration are not yet present. Frame/chest legacy caps and
projectile archive remain independent limitations.

### EJW1 atomic profile archive
The explicit QA disk envelope carries exact native DVXL bytes and the
canonical ESL1 ledger together, plus base seed and a versioned local
catalog/placement SHA-256 identity. It never contains a baked template or
JAR. Changing a cell with the same dimensions, changing placement salt,
wrong seed, CRC corruption, legacy reader, stale writer and existing
directory all refuse. Two actual native reopens preserve edits, chest,
collected elytra and 180 synthetic or 63 authorized local catalog
sentries; a writer cannot silently remove ledger history or resurrect
a dead guard. This profile still requires explicit fallible session
binding: the ordinary App and menu do not yet open it.

### Exact gateway numeric contract (not yet App routing)
A direct reference oracle invokes official Java 1.21.1 gateway methods
with synthetic chunk and level objects (no server startup). Rust matches
475 rows: 7 shuffled twenty-gateway orders, 20 ring positions, 120 ray
queries with exact double bits and queried chunk order, 210 tallest-block
cases, 105 spawn scans, 12 fallback island shapes and all 45 ordered
gateway writes (32 air, 12 bedrock, one gateway). Source-confirmed mutable
spawn cursor behavior matters: the Java scan retains its reused
BlockPos cursor, so a successful scan returns the maximum corner, then
the following tallest-block search resolves the actual surface. The
numeric test preserves that behavior rather than substituting a guessed
nearest immutable point. No reference classes or external assets included.

### Native gateway transaction and persisted paired routes
Issue two inner gateways in the official shuffled order before either
is used, then establish outer links in reverse order using real procedural
chunks. The exact 45-cell cavity is prepared as a transaction; a stale
edit refuses every write. Outer Y is unshifted Java, while the protected
central arena retains its +96 compatibility offset and safe central
return fallback when there is no usable floor on the legacy ring.
The real native fallback fixture base 0/index 0 resolves an empty ray
and places exactly 451 island cells, matching the numeric feature.
EJW2 extends the isolated EJW1 archive with canonical EGB1 paired-route
state: issued/unlinked slots, persistent links, CRC, seed, ordered index,
edited gateway center validation and history preservation. Two reopens
recover links without rebuilding them, including the 451-cell island.
Same behavior locally with synthetic and local authorized catalog; no
ordinary App/portal key hook or public preview yet.

### Opt-in live library boundary (no ordinary activation)
New feature `qa-end-java-runtime` compiles the direct Java profile in a
non-test executable while preserving the ordinary feature-off path.
No legacy EAP1 encoder or synthetic region resolver is enabled live.
The World synchronous fallback path for player edits/prime uses the
same regional resolver and queues native markers for the session.
An unsupported query reports an error; the scratch chunk is not a
resident or save chunk, further edits/snapshots refuse, and no
legacy/approximate island is substituted. Asynchronous typed generation
remains separate. Edited chunks kept resident outside the active radius
no longer keep shulkers active: all 180 synthetic records become dormant
and restore exact health/position state on reactivation. The feature has
no normal menu/root activation yet.

### Real headless App runtime bridge
Under the explicit new feature, the actual App owns a typed region
queue separate from ordinary/static generation, flushes native sync
owners and deactivates retained-but-inactive shulkers. Actual dragon
death issues the next gateway; the real travel path links and returns,
keeps the 40-tick cooldown, and cleans untracked unedited ray chunks.
The actual App primes and streams from the Java profile, hits a native
ship frame through the normal ray, drops elytra and opens a native
chest through its UI. Three ordinary gateway App regressions remain
green with the feature compiled but inactive. Ordinary save explicitly
refuses while this injected owner has no attached profile archive.
Signed menu/launcher and App archive save/load are the next step.

### Actual App save/reopen and inactive dimension
The explicit live owner stores the EJW2 envelope atomically at the
standard `mundo.dvxl` path. The existing App snapshot includes its usual
player/items/chests/world, plus source-bound ledger and gateway book;
the projected native End state excludes the separate guard ledger.
The actual App F9 load from its exact attached path creates a fresh
runtime/cache/pool and refuses a copied path through the ordinary
reader. Actual headless tests save and reload twice, including with
the End inactive in Overworld, return through the original gateway,
retain collected elytra, single chest loot and unchanged prior bytes.
Unattached runtime still refuses ordinary saves. Initial signed
room activation is not yet included.
