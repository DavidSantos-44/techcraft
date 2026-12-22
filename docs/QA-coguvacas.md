# Coguvacas — candidata QA, 1.21.1

Base fbd96aaf01026a1ed6834048c81a2b723bce41df. A frente é separada da Geral16.

Mojang descreve as duas variantes, tigela com ensopado, balde com leite,
conversão permanente em vaca com tesoura e reprodução por trigo:
https://www.minecraft.net/en-us/article/mooshroom
A existência das duas variantes anteriores a 1.21.1 está documentada em
https://www.minecraft.net/en-us/article/minecraft-1-19-3-pre-release-1
A candidata reaproveita os itens existentes, colhe cinco cogumelos da cor
correspondente, preserva identificação, coordenadas e saúde da vaca convertida.
A vida do adulto e o uso de ferramenta são verificados antes da mutação.

A variante é um tag FAR4 de espécie (6/7), 33 bytes por registro, sem IDs
de item/bloco novos. DVXL v66 usa MCF4 de 8 bytes condicional à existência
de pelo menos uma coguvaca. Em save misto com ovelha colorida, v66→v58;
versões anteriores preservam bytes e não podem ocultar FAR4. Integração
posterior deve desempilhar v66 antes das versões 65...58.

Modelos usam as duas folhas locais `entity/cow/red_mooshroom.png` e
`entity/cow/brown_mooshroom.png` com geometria bovina e três plantas
cruzadas dos tiles de cogumelo existentes. Sem asset de terceiros.
Dois layers novos anexados ao fim do atlas desta branch (32 KiB sem mip);
o número de layer deve ser remapeado quando integrar observer/tiles novos.

A cena e os testes são QA. Não há geração natural, raio funcional nem
ensopado suspeito, porque a base ainda não tem os sistemas correspondentes.
A alimentação por trigo distingue coguvaca de vaca comum; razão de mutação
rara e RNG de descendência são hipótese candidata, não auditados no JAR
Java 1.21.1. Não afirmar paridade até essa auditoria e teste visual.

`cargo run --locked --example dot_qa_coguvaca -- <pasta-nova>` cria
`mundos/qa-coguvacas-e-ensopado` com vermelha, marrom, vaca comum,
tigelas, baldes, tesoura e trigo. Não abre mundos pessoais.
