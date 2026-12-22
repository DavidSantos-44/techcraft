# HUD de efeitos locais

Candidato independente: lê ícones de efeitos e fundos do JAR/pacote
local na abertura, converte em retângulos RGBA e usa os nomes pt-BR do
mesmo catálogo. Nada da Mojang é incluído no repositório ou ZIP.

O HUD com arte local usa duas fileiras no canto superior direito
(benefícios e efeitos nocivos) com ícones de 24 pixels lógicos, sem
texto ocupando a visão. Nome, nível e tempo aparecem no inventário
pessoal, à direita, usando cartão largo ou compacto com tooltip.
Janela sem espaço fica desobstruída. A interface anterior permanece
como fallback sem arte local. Não altera efeitos, save ou controles.

Critério: 19 ícones e três fundos com PNGs sintéticos distintos,
nomes locais acentuados, cinco tamanhos de janela, cache em 120 frames
bit a bit, piscar/expirar, App com baiacu e leite, e regressões do HUD.
Bancada de CPU compara exatamente os mesmos vértices com e sem cache
por 600 frames cada; não mede FPS, GPU, ou o Acer. O piscar usa a fase
já existente; comparação pixel a pixel e cadência visual da referência
Java 1.21.1 ainda dependem da tela do jogador.
