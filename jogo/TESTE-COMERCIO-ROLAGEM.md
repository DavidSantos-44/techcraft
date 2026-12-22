# Comércio — lista, rolagem e índices Java 1.21.1

Referência primária: [MerchantScreen, Yarn 1.21.1 build 3](https://maven.fabricmc.net/docs/yarn-1.21.1+build.3/net/minecraft/client/gui/screen/ingame/MerchantScreen.html) e [Constant Field Values](https://maven.fabricmc.net/docs/yarn-1.21.1+build.3/constant-values.html#net.minecraft.client.gui.screen.ingame.MerchantScreen.MAX_TRADE_OFFERS). Constantes verificadas: 7 linhas visíveis; 88×20 por botão; ícones de compra/venda iniciam em 5/35/68; área de rolagem de 139 px, thumb de 27 px e largura 6 px. O painel próprio conserva os ícones preparados a partir da instalação local. Leitura opcional de scroller/scroller_disabled em gui/sprites/container/villager, com proporção 6×27 validada e preparo uma vez na inicialização; ausência usa fallback existente. O recorte do atlas original e a arte integral ainda necessitam confirmação na instalação. Não inclui assets externos.

Critérios:
- Novato mostra só as 2 ofertas desbloqueadas e as linhas vazias não negociam; mestre mostra 7 de 10, último scroll = 3. Índice real 9 continua 9 após clicar a sétima linha da última página.
- Roda do mouse e arrasto da barra alteram só a página, sem trocar oferta/entradas/resultado, hotbar, usos ou XP. Ao fechar, offset e estado de arrasto zeram; a sessão continua transitória e nenhum formato de save muda.
- Todas as proporções preservadas em quatro aspectos; clique e geometria partilham o mesmo layout. O teste App compra uma oferta de índice real 9 (3 esmeraldas), sem afetar os nove outros índices.
- Fixture autoral de dois PNGs marca enabled/disabled, escala 2× para 6×27, verifica cores reais no retângulo desenhado e comportamento sem arquivos locais; nenhum PNG da Mojang no repo.
- Gate separado deve conservar os marcadores anteriores de transação e save; nenhuma tabela de preços ou regra de desconto nova.

O mesmo `dot_qa_restock_dia` (sem um mundo extra) tem agora o aldeão da direita mestre e 3 esmeraldas para verificar a última oferta; a primeira do mesmo aldeão continua esgotada até o próximo dia. A preparação recusa pasta existente.
