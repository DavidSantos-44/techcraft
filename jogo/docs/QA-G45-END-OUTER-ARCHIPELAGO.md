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
