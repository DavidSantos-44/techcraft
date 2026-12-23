# Fruta do coro: decoração do cooldown e sessão

Recorte independente sobre `dot/qa-coro-cooldown`, sem mudança de save, assets, End, teleporte ou mundo padrão existente.

Referência factual: cliente oficial Minecraft Java 1.21.1, publicado pela Mojang, SHA-1 30c73b1c5da787909b2f73340419fdf13b9def88. Consulta verificada em memória, sem retenção do JAR, classes, código ou texturas. A decoração em `GuiGraphics.renderItemDecorations` usa ícone lógico 16×16, retângulo branco ARGB 0x7fffffff; na coordenada vertical de tela, topo floor(16(1-f)), altura ceil(16f). f é a razão restante do cooldown. Nenhum recurso da referência entra no repo.

O HUD existente recebe apenas o número quantizado de linhas de 0 a 16 para pilhas da fruta do coro; o retângulo de seis vértices é ancorado na base do ícone já desenhado. Em cada tela Java, o retângulo coincide com os limites do ícone; a hotbar e painéis legados conservam as margens já existentes, sem redimensionar os itens. O cache de hotbar invalida somente quando a quantidade de linhas muda. Quando zero, nenhum vértice é produzido. Outros itens não mudam, e não há lookup de asset novo, timer externo ou alteração de shader.

Mundo novo e abertura de save começam com EatingUse vazio; troca de dimensão e slot não zera cooldown. O relógio usa a mesma progressão de 20 ticks da frente original, inclusive com tela de inventário em jogo. A prova App usa mundo descartável sem apoio no End, outra dimensão, seleção de itens e criação de mundo novo.

Gate: 40 meios ticks, quads 16/8/1/0, cache e bytes idênticos sem efeito, inventário Java proveniente de fixture sintética própria, três pilhas da fruta em dois tipos de slot, pão inalterado, mudança de dimensão e reset em mundo novo; regressão consumo/teleporte prévio. Sem alegação de medição de FPS ou aprovação de tela.
