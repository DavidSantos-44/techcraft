# Paleta de corantes e lã

A lã branca preserva os IDs anteriores. Quinze lãs adicionais ocupam
BlockId 598–612 / ItemId 705–719; os 16 corantes ocupam ItemId 689–704.
Dente-de-leão e grãos de cacau são distintos (BlockId 613 / ItemId
720–721). A faixa 578–597 pertence à frente de placas e fica como ar
no candidato original; neste integrador os 20 estados de placas reais
ocupam o intervalo antes das lãs. Os IDs de camadas do atlas
são relativos ao último material anterior; integrar em sequência com
lulas, moldura luminosa e placas para evitar colisões.

A partir da Java 1.20 é permitido recolorir lã já tingida: 240 combinações
entre cores diferentes, sem consumir a pilha se as cores são iguais.
O corante é item próprio, separado da matéria-prima. A tabela local
de receitas resolve 16 lãs e 16 corantes sem colapsar todas em branco,
e papoula/dente-de-leão nunca são a mesma entrada. Receitas próprias
cobrem as misturas, lã de linha, fontes existentes e cacto na fornalha.
A tinta preta é feita da bolsa de tinta normal (ID 685), incluída neste integrador;
dente-de-leão e cacau ainda não têm geração natural completa. Não há
ovelhas coloridas, tapetes, camas coloridas, terracota ou corantes em
placas neste candidato. Nenhuma regra de geração normal foi inventada.

As 16 novas camadas RGBA de 64×64 adicionam 256 KiB de atlas base
(antes de mipmaps); a arte original é lida da instalação local, não
embutida. Os modelos de lã e flor colocados são mapeados aos arquivos
locais; ícones dos corantes leem o sprite e compartilham o caminho que
desenha itens na mão e no chão.

Critério: 16 cores distintas em registro, arte, malha, drop e save;
240 recolorações e 16 recusas sem consumo; livro agrupado por cor,
categorias Criativo; App coloca, quebra e reabre sem voltar a branco.
Bancada CPU de 768 grades compara o algoritmo anterior contra uma
única preparação de grade/ingredientes, mesma prioridade de receitas,
sem alocação por receita sem forma. Não é medição de FPS.

Referências primárias: notas da Java 1.20 sobre recoloração:
https://feedback.minecraft.net/hc/en-us/articles/16499677456781-Minecraft-Java-Edition-1-20-Trails-Tales
e Village & Pillage sobre separação dos corantes:
https://www.minecraft.net/nb-no/article/village---pillage-out-java-
