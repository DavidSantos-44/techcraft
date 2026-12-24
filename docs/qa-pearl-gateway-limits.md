# QA: pérola e gateway do End — recorte comprovado e limites

Escopo: desenvolvimento isolado após PRL1 e Geral27. Sem novo ID, save,
mundo normal, portal aprovado ou pacote. Esta prova não promove travessia.

Referência Java 1.21.1: [EndGatewayBlock](https://maven.fabricmc.net/docs/yarn-1.21.1%2Bbuild.3/net/minecraft/block/EndGatewayBlock.html)
expõe a interface de portal createTeleportTarget; [EndGatewayBlockEntity](https://maven.fabricmc.net/docs/yarn-1.21.1%2Bbuild.3/net/minecraft/block/entity/EndGatewayBlockEntity.html)
expõe estado e seleção getOrCreateExitPortalPos. A [nota oficial 1.21](https://www.minecraft.net/fi-fi/article/minecraft-java-edition-1-21)
confirma que pérolas por portais podem posteriormente transportar o dono à
dimensão em que colidiram. A auditoria factual anterior (1.21.1) e a prova
Flight::gateway já registram posição de destino fornecida externamente,
movimento (0,-1,0), nenhum dano/teleporte do dono durante a transição e
impacto posterior distinto. Não distribuímos código ou ativos. Neste
check atual o acesso ao manifesto oficial esgotou tempo; seleção exata
do exit, âncora, cooldown do bloco e persistência do estado não receberam
nova prova por bytecode. Não inventar esses dados.

O caminho TechCraft disponível não é equivalente por construção:
- EndGatewayPair::for_seed é um único par determinístico adaptado à
  geografia do jogo, não um registro Java de exit/exactTeleport.
- gateway_landing gera chunk ausente, escolhe o primeiro piso de pedra
  do End em anéis e dois blocos livres. Não prova regra Java de
  localização nem estado do bloco. Não usar como oráculo exato.
- App::try_end_gateway teleporta diretamente o dono, zera velocidade,
  muda seu estado de voo e usa cooldown global de dois segundos. Não
  deve ser chamado para uma pérola.
- PRL1 atual certifica apenas a sala Overworld assinada, seed e três
  marcas, com a dimensão ativa definida no DVXL interno. Não há endereço
  de exit nem relógio de gateway; não estender esse escopo escondendo
  estado novo no record de 48 bytes.

Prova App negativa: lançamento real contra a parede da sala descartável;
só o voxel que de fato seria acertado vira um gateway falso, sem exit.
O contato identifica gateway, mantém o registro do voo exacto (inclusive
duas reaberturas PRL1), mantém o dono e a única unidade consumida,
normal recusa as duas gravações. Ao trocar o gateway falso pelo bloco
de pedra conhecido, a colisão real posterior resolve apenas uma vez,
5 HP, retorna DVXL sem envelope. Nenhuma rota falsa, teleporte precoce,
dano ou perda de item. É recusa explícita, não prova de travessia.

Próxima condição para ativação: prova positiva Java 1.21.1 da escolha
do exit, âncora, cooldown/estado e gatilho de entrada; destino residente
certificado no motor, com sessão End assinada própria. Só então integrar
a atualização da própria pérola e testar a reabertura entre transição
e impacto sem alargar o leitor PRL1 comum.
