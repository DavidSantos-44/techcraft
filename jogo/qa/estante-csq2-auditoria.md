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
