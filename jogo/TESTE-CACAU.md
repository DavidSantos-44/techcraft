# Cacau e biscoito — candidato de jogo-base

- Referência: Java 1.21.1, dados/modelos conferidos em arquivo oficial temporário (SHA-1 do cliente `30c73b1c5da787909b2f73340419fdf13b9def88`, mapeamentos `2244b6f072256667bcd9a73df124d6c58de77992`). Nenhum arquivo Mojang foi incluído.
- Grão mantém ID721 e receita de corante marrom. Biscoito tem ID787, nutrição 2, saturação 0,4, 64 por pilha. Receita em linha horizontal trigo/cacau/trigo dá oito. Cacau tem 12 estados compactos 821–832 (três idades, quatro direções do apoio), sem novo formato de save.
- Plante no lado de um tronco de selva, em célula vazia residente. Uma unidade gasta em Survival, nenhum gasto no Criativo. Farinha de osso aumenta uma idade; idade dois recusa sem gastar. Em random tick selecionado, probabilidade 1/5, sem requisito de luz; usa a cadência local já existente, não afirma equivalência temporal global com Java.
- Quebra dá um grão verde, três maduros, sem bônus de Fortuna; tabela de loot local inclui decadência por explosão. Perder apoio residente remove e dropa sem duplicar. Fluxo usa a regra existente de plantas quebráveis, sem mexer em geometria/físicas de água.
- Limites explícitos: variantes de madeira de selva descascada e com casca integral não existem nesta base, não são inventadas. Geração natural de cacau, interação especial com pistão, destruição indireta através de fronteira de chunk frio e direção alternativa do contexto de colocação de bloco continuam pendentes; não há alegação de paridade completa. Opt-in de QA apenas no ramo, main, updater e saves pessoais intactos.
- Modelos de bloco e sprites vêm da instalação local em runtime; atlas/cache único, 5 novas camadas (3 estágios e 2 itens). Arte neutra própria na falta do pack, como o restante do projeto.

Teste no cenário preparado: colocar, duas aplicações de farinha, quebrar, fabricar biscoito, comer, salvar/reabrir. Para prova com arquivo original local sem embutir, executar `TECHCRAFT_TEST_COCOA_JAVA=<jar> cargo test --locked --test dot_cacau cocoa_reference_actual_local_1211 -- --ignored --nocapture`.

## Prova separada de geração natural (não ativa no jogo comum)

O arquivo oficial jungle_tree Java tem decorator de cacau com probabilidade 0,2; as variantes de arbusto, árvore gigante e sem cipó não. O método do decorator limita os troncos considerados aos três níveis inferiores, usa chance ≤0,25 por face horizontal, exige ar e sorteia idade 0–2. A prova qa-natural-cocoa usa a distribuição verificada em TreeSpecies::Jungle (árvore pequena), com hash próprio. A geração comum não muda nem mesmo com esta feature: só o ponto de entrada generate_chunk_cocoa_probe() da bancada chama a versão experimental. Ela nunca substitui um voxel existente e exige apoio de tronco real no mesmo chunk, após todas as estruturas/plantas. Ainda não cobre a face que cruza uma borda fria; não será ligada à geração comum até que o suporte seja resolvido sem reaparecimento indevido de vagens em saves editados.

## Apoio de vagem em fronteira de chunk carregado depois

Ao inserir ou reativar um chunk, consulta a máscara de IDs já mantida pelas seções (duas palavras por seção, até cinco chunks; nenhuma varredura de células nas seções sem cacau). Somente a vagem sem apoio de madeira real é removida quando os dois lados estão residentes. Se um chunk faltar, não presume ar. A chegada em qualquer ordem mantém o par válido; se o tronco foi destruído enquanto a vagem natural estava fria, remove e gera o drop apenas uma vez quando ela volta. Não precisa de uma fila efêmera nem de versão nova do save. Neste ramo, a prova de geração natural continua restrita a apoio e alvo no mesmo chunk; a próxima etapa é planejar vagens de borda sem inventar tronco.

## Cacau no terminal de pistão

A inscrição oficial do bloco Java 1.21.1 usa PushReaction.DESTROY, força de quebra 0,2 e tag mineable/axe. O pistão comum desta frente destrói a vagem no terminal da fileira (até 12 blocos móveis antes dela), preserva o estado original em evento consumido uma única vez e produz seu loot local conforme idade. O ovo do dragão conserva seu caminho anterior. Três idades foram exercitadas com 0, 1 e 12 pedras, respectivamente; o apoio de tronco ao lado ficou intacto e a fileira reabriu sem novo drop. Não amplia os tipos de pistão atualmente representados.

## Costura de geração em coorte de chunks novos (QA)

A fase de geração pura entrega a intenção da vagem cuja célula e tronco caem em chunks distintos, com o alvo como único dono. A bancada generate_cocoa_region_probe() materializa no máximo 49 chunks novos, e uma segunda fase confere o tronco real, ar real e que os dois chunks não foram editados. Candidato sem vizinho, com apoio perdido, alvo ocupado ou chunk editado é recusado. Ordena propostas por célula e apoio para que executar as ordens de geração opostas produza o mesmo estado. No conjunto de 49 chunks (seed 20261212, centro 70,34), ficaram 64 vagens totais, 3 atravessando costuras, e 3.211.264 voxels comparados com o baseline; todo delta autorizado é vagem nova em ar. A iluminação inteira e as ordens opostas são idênticas. Ainda é uma bancada, não um provider conectado ao streaming comum.

## Provider explícito de geração QA (não integrado ao menu)

Com feature `qa-natural-cocoa`, somente o construtor interno de mundo e o
pool explicitamente vinculados à seed usam intenções de decoração do cacau.
A geração comum continua desligada, inclusive quando compilada com a feature.
O cache de intenções é mantido apenas em chunks com candidatos; resolução
somente na chegada, por no máximo cinco chunks-alvo, sem trabalho por frame.
A edição real do alvo ou suporte prevalece; uma intenção de maior prioridade
ainda sem suporte residente espera, resultados obsoletos não substituem
chunks residentes e um pacote já consumido não pode ser reinserido como novo.
A iluminação permanece a mesma; a notificação de geometria acompanha a
chegada. O teste de 49 chunks interliga dois workers, prime real, 3 fronteiras,
3.211.264 blocos, 64 cacaueiros, relight e edição. Uma segunda prova usa
persistência normal de edições e rebind explícito da mesma seed em QA.
O perfil **não** é serializado, nem ativado no menu ou mundo comum; não é
distribuído nesta etapa, e ainda exige persistência/autenticação de perfil
QA e teste de sessão App antes de qualquer integração de lançamento.
