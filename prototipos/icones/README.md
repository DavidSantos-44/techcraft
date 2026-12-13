# TechCraft · biblioteca original de ícones

Primeiro conjunto da [issue #2](https://github.com/DavidSantos-44/techcraft/issues/2): nove objetos com silhuetas próprias e quatro candidatos de uma família de máquinas. Todos são desenhos originais deste protótipo. Não há textura, captura, paleta ou arquivo de terceiros em nenhuma etapa. Os IDs da família são sugestões para revisão, não nomes de itens já integrados.

![Contato: cor à esquerda, silhueta à direita, escala nearest ×6](resultados/contato.png)

Acima, a faixa numerada indica as rampas na ordem: **1 aço**, **2 ferro**, **3 cobre**, **4 latão**, **5 madeira**, **6 borracha**, **7 energia**. Em cada cartão, a versão esquerda conserva as cores e a versão direita pinta os mesmos pixels opacos de preto. A folha não é atlas; não empacotar no jogo.

## Dados e reprodução

```sh
python3 -m unittest -v test_laboratorio.py
python3 laboratorio.py --contato resultados/contato.png --metricas resultados/metricas.json --exportar exportados
python3 benchmark.py
```

Testado no Python 3.12.16; somente a biblioteca padrão. `dados/icones.json` é a fonte editável. Cada item tem 16 linhas de 16 símbolos, coordenadas desde o zero, Y crescendo de cima para baixo. `.` é RGBA `0,0,0,0`. Os demais símbolos referem à `legenda` do item (material, tom 1–5), sempre alfa 255. `dados/materiais.json` contém RGB sRGB em hex, do contorno ao brilho: `12345`, `abcde`, `fghij`, `klmno` apontam, respectivamente, para primeiro, segundo, terceiro e quarto material do item.

Os exportados são PNGs RGBA8 de 16×16, sem filtro interpolador, antialiasing ou recorte. Use nearest na visualização e importação. `resultados/metricas.json` registra dimensões, pixels opacos e transparentes, cores usadas, perímetro, furos e SHA-256 por PNG; o teste da CLI regenera e compara a folha e as métricas byte a byte no ambiente ensaiado.

## Contrato para o Muse

- Mapear IDs do laboratório para IDs reais do item após revisar as silhuetas e os materiais. A fonte de verdade é a grade + as rampas; não extrair ícones da folha de contato.
- Preservar os quatro canais e as coordenadas inteiras do recorte no atlas existente. Não aplicar interpolação, AA ou substituição de matiz global. Se a UI usar mipmaps/filtros em outros contextos, a amostra na UI precisa preservar 16×16 com nearest; verificar halos em todos os fundos.
- Nas máquinas, apenas na área da frente `x=6..10, y=5..9` muda o mecanismo. O contorno preto identifica a família, não cada SKU. No próprio ícone de cor, rotor em cruz, ferradura, trilha em degrau e bandejas distinguem os quatro mecanismos.
- Revisar inventário em escala nativa 1× e os fundos reais do jogo antes de publicar no jogo. A folha 6× não substitui o teste do renderer. Não há assets do jogo extraídos/importados, integração nem alterações em build ou release.

Veja [RUBRICA.md](RUBRICA.md) para o laboratório funcional, a autoavaliação, os limites e a estimativa de custo.
