# Estante entalhada: prova CSQ2 multi-posições (diagnóstico; não jogo)

## Evidência e limites

- O [changelog Java 1.20 de Mojang](https://feedback.minecraft.net/hc/en-us/articles/16499677456781-Minecraft-Java-Edition-1-20-Trails-Tales) estabelece seis posições de livro, sinal do comparador associado à última interação, ordem e suporte a funis. O [artigo oficial](https://www.minecraft.net/en-us/article/chiseled-bookshelf) descreve a interação e precedência de slots de automação.
- Os documentos Yarn para Java **1.21.1 build 3** identificam os métodos de [bloco: posição, clique, substituição, comparador](https://maven.fabricmc.net/docs/yarn-1.21.1%2Bbuild.3/net/minecraft/block/ChiseledBookshelfBlock.html) e os campos de [entidade: inventário e último slot, NBT/componentes](https://maven.fabricmc.net/docs/yarn-1.21.1%2Bbuild.3/net/minecraft/block/entity/ChiseledBookshelfBlockEntity.html). São metadados e assinaturas, não a implementação dos métodos. Não concluem a orientação de colocação nem a lógica exata do loot.
- Não há cliente/servidor Java 1.21.1 autorizado localmente nesse ambiente. Não consultamos binários ou assets externos. Comentários comunitários sobre Toque Suave não estabelecem o comportamento exato dessa versão. **Colocação, quebra, retorno do bloco, conteúdo preservado/solto e automação continuam desativados.**
- O subconjunto tipado TechCraft já suporta livro e livro encantado com nome/encanto; não afirma representar integralmente livros escritos, livro e pena ou livro de conhecimento.

## Diagnóstico implementado

`qa-chiseled-bookshelf-multi-carrier` compila **apenas os testes** do novo módulo. Não instala `CSQ2` no App, leitor normal, manifesto, World, comparador, registro, atlas ou pacote. As funções antigas de `CSQ1` foram mantidas. As orientações dos quatro fixtures são fornecidas explicitamente; não são regras de Java. O limite de 64 registros e os limites de coordenadas são de QA, não limites do Minecraft.

O envelope `CSQ2` contém bytes nativos DVXL internos, posições canônicas ordenadas, estado/ocupação e seis slots com metadados/livro. CRC e recodificação canônica impedem registros duplicados, ordem não canônica, contagens/posição/id inválidos e payload truncado. O inventário, sinal e identidade de cada coord são independentes; todas as mutações de `World`+registro+stack passam por pré-validação. Desanexar um registro preenchido é recusado, pois não sabemos o loot. Snapshot nativo precisa coincidir exatamente com os IDs no mundo; dimensões inativas não podem conter esse ID. Migração explícita em memória de CSQ1 preserva os bytes de origem. Gravações demonstradas usam **pasta descartável exclusiva de teste**, não uma API de gravação de runtime.

## Gate para gameplay futuro

1. Verificar o arquivo autorizado local Java `data/minecraft/loot_table/blocks/chiseled_bookshelf.json` e os resultados de colocação em cada uma das quatro orientações, incluindo clique no topo/face lateral e posição do jogador. Não inferir orientação a partir dos modelos.
2. Observar a decisão do bloco no mesmo Java ao quebrar vazio/preenchido com mão, ferramenta sem Silk e ferramenta com Silk. Determinar as pilhas de bloco e livros resultantes, a identidade/nome/encantos, conteúdo ou componentes transportados; verificar perda por causas adicionais antes de habilitá-las.
3. Somente depois, ligar transação real no App em sala L separadamente assinada, sem mudar o leitor CSQ1. Prevalidar colisão/suporte/consumo, inserir o registro e bloco de forma atômica, atualizar malha/luz/comparador. Na quebra, validar loot e capacidade do destino antes de remover. Recusar outras formas de mutação (pistão, explosão, funil, Creative) até suas fontes/provas próprias.
4. Executar novamente o pacote existente, o leitor normal, CSQ1 byte-exato e a nova sala com colocação/quebra/reaberturas reais no Windows/Linux e tela local. Não reaproveitar IDs em outros modos.

## Adendo posterior: contrato de colocação e quebra confirmado

A auditoria separada do servidor oficial Java 1.21.1 confirmou os seguintes fatos (servidor SHA-1 `59353fb40c36d304f2035d51e7d6e6baa98dc05c`; mappings SHA-1 `03f8985492bda0afc0898465341eb0acef35f570`). Não há binário, código Java ou arte redistribuídos neste delta:

- A direção da frente é a oposta à direção horizontal do jogador; a face clicada não determina a orientação.
- Uma mudança de propriedades do mesmo bloco não é remoção. Quando removido/substituído por outro bloco, o conteúdo não vazio é ejetado pelos slots 0 a 5, o bloco-entidade é limpo e a saída do comparador é notificada se havia conteúdo.
- O loot do bloco é condicionado a Toque Suave nível mínimo 1 e resulta em uma estante simples. Sem Silk, não há item estante. Os livros são ejetados nas duas situações; o item do loot não copia o conteúdo. Um componente CONTAINER artificial não prova ocupação visual sem estado correspondente e permanece recusado.

`qa-chiseled-bookshelf-multi-lifecycle` liga **somente** a prova processual explícita `--techcraft-qa-shelf-multi-lifecycle-probe`, em raiz L autenticada, com marker descartável próprio, catálogo de item local já validado e caminho CSQ2 novo. Usa o registro real Item3800, DVXL e arquivo de drops existente. O CSQ1 anterior é lido somente para validar e comparar bytes. Não ativa uma sala nova nem permite que o App comum leia CSQ2.

O contrato foi implementado após admissão externa do evento, e não equivale a gameplay completo: as quatro orientações são fornecidas como cardinais pela fixture; raycast, colisão, conversão de yaw de fronteira, tempo de mineração, desgaste da ferramenta, responsável por Creative e outras causas de quebra, e despachante de comparador ainda não estão ligados. A notificação lógica de comparador é retornada como witness somente quando havia conteúdo. As velocidades dos drops são da infraestrutura TechCraft, não uma alegação sobre RNG do Java. Esses itens continuam como gates para promoção; o contrato não copia comportamento não comprovado.

## G43 bridge incremental: sala multi App com marcadores próprios

O feature separado `qa-chiseled-bookshelf-multi-app` amplia somente o binário L dedicado de QA. Usa o mesmo modo L e hash do executável *dessa* compilação, em cópia isolada do pacote. Os dois marcadores adicionais `qa-shelf-multi-app-root.txt` e `mundos/qa-estante/qa-shelf-multi-app-world.txt` vinculam exclusivamente uma sala CSQ2; ausência de ambos mantém CSQ1, marker parcial/incorreto ou feature ausente recusa. O gerador `qa_shelf_multi_app_stage` exige `mundos` vazio, raiz nova e atualizador off, nunca migra/sobrescreve CSQ1.

O App usa raycast próprio, quatro frentes e limites oficiais Java1.21.1 auditados: exige normal igual à frente; coordenada horizontal para N=1−x, E=1−z, S=x, W=z; limites .375/.6875 (igual avança), topo se y>=.5. Os seis slots e última interação são por posição; comparador é realmente atualizado pelo scheduler TechCraft, não um valor injetado. Snapshot `game_to_bytes_with_discoveries` real + envelope CSQ2 valida antes de gravar/substituir. Prova processual separada exige marker `qa-shelf-multi-app-proof.txt`.

A colocação está limitada nesta etapa às quatro células de piso X5/Z9, X14/Z9, X9/Z5, X9/Z14, em sala de QA. A bancada e os 36 ingredientes permitem fabricar 4 itens reais; raycast da face superior, célula AIR e AABB não sobreposta ao jogador/mob são precondições, e orientação é oposta ao setor horizontal do jogador. Java yaw é `floor(yaw/90+0.5)&3` (S/W/N/E); conversão TechCraft zero norte, positivo oeste, para Java `180−degrees`. A prova usa setores e limites de yaw e interação real com as estantes recém-colocadas. Enfileira relight, malha, redstone/fluidos depois da transação. Nenhuma colocação geral fora das células, Creative, quebra, desgaste ou mineração nesta etapa. A prova de lifecycle anterior continua separada. Não há pacote ou aprovação visual Acer.
