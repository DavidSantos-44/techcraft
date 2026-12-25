# Mesa de cartografia — transações no App headless

Base exata `4eb815418e0611c3ece0419d937ea0a92404a4fe`.
Escopo QA test-only MCQ1 marcado; sem novo IDs, bloco físico, pacote,
artes ou mudanças no jogo ordinário.

## Referências e limites

[CartographyTableScreenHandler Java 1.21.1 (Yarn)](https://maven.fabricmc.net/docs/yarn-1.21.1%2Bbuild.1/net/minecraft/screen/CartographyTableScreenHandler.html)
e [constantes da classe nessa versão](https://maven.fabricmc.net/docs/yarn-1.21.1%2Bbuild.1/constant-values.html)
documentam slots 0 (mapa), 1 (material), 2 (resultado) e atualização de
resultado. [Mojang Cartography Table](https://www.minecraft.net/en-us/article/block-week--cartography-table)
documenta ampliação com papel, cópia com mapa vazio e bloqueio com
painel de vidro. A criação de mapa vazio diretamente na mesa é descrita
para Bedrock, não é ativada. As regras de identidade/custos e escala
oriundas do core NativeTable previamente auditado Java1.21.1 são
reutilizadas, não reimplementadas. Não se infere comportamento de
quick-move, take por botão direito, hotbar swap, sons ou layout Java.

A base não registra mesa de cartografia nem painel de vidro. A mesa
de teste abre por entry explícita headless, **não** por bloco substituto.
IDs 65000–65002 permanecem fixtures já existentes; o painel fixture é
consumido integralmente (carrier continua recusando estoque do painel).
O catálogo local validado da sala contém somente os inputs de mapa
previamente comprovados; não foi possível acessar o JAR real do Acer
para verificar modelo, receita, textura e GUI da mesa. Não há registro
do bloco nem prova jogável/visual da mesa física.

## Fluxo App real

Dois slots temporários em grid existente e resultado separado, cliques
reais do App. Validação canônica antes de admitir cursor nos slots;
preview NativeTable não debita nem aloca. Take usa a preview capturada
na alteração de entrada e valida novamente versão/map/store/cursor.
Escopo fechado, alteração da revisão recusa sem consumo; reconsulta da
preview permite novo clique consistente. Fechar UI limpa estado de
preview e usa retorno já existente de inputs/cursor ao inventário ou
drop. Save durante UI aberta é recusado. Não se escreve estado
temporário da mesa no MCQ1; os itens retornados são persistidos com
MapStore e claims no pipeline já auditado.

Teste: mapa original criado em uso real; duas cópias de uma unidade
cada consomem 2 blanks e deixam três mapas de mesma identidade.
Ampliação de uma cópia consome um papel, aloca novo ID e raster vazio.
Bloqueio de segunda cópia consome o único painel fixture, guarda
snapshot de pixels e independente do mapa original. Original continua
atualizável, bloqueado recusa alteração e ampliação. Slot inválido,
cursor ocupado, preview stale, papel sem mapa, output repetido, UI
aberta e close rollback testados. Dois reopens preservam três stacks
de IDs distintos, cores e contagem ordinária. Nada de fonte real
embutida; fixture sintética original intacta.
