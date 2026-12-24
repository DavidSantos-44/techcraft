# Raposa (frente muse/raposa, base 793d65b)

## Já existia
Baga doce (item + arbusto), galinha/coelho como mobs, peixes na
frota separada do bacalhau, itens largados no chão, reprodução
genérica do curral, corda/trela e persistência de animais.
Não havia raposa jogável nem bioma taiga comum (só taiga
nevada, temperatura < 0,28).

## Implementado nesta frente
- **Raposa HP 10**, grupo de 2–4, teto 6: vermelha na faixa
  fria temperada (floresta/planície com temperatura < 0,45,
  no lugar da taiga comum que o jogo não tem) e de neve na
  taiga nevada. ~20% nascem segurando item clássico (esmeralda,
  ovo, pé de coelho, couro, pele de coelho, pena, trigo) e
  ~5% filhotes sem confiança.
- **Item na boca**: pega item largado melhor que o atual
  (comida > esmeralda > ovo/pé > couro/pele/pena > trigo >
  resto) largando o anterior; come a comida da boca após
  ~25 s e se cura 2; morta, dropa o item segurado (filhote
  também). O item aparece desenhado na frente do focinho.
- **Caça com salto**: galinha, coelho e peixe (bacalhau,
  salmão, tropical; baiacu não) num raio de 16, salto de
  2–5,5 blocos, mordida de 2. O loot do peixe cai no chão e
  ela pega se valer mais que o da boca.
- **Dorme de dia** se estiver segura (15–40 s por cochilo);
  acorda à noite, com ameaça, dano, cortejo ou baga na mão.
- **Foge de lobo** (16) e do jogador (12) — menos com baga
  doce na mão, que atrai. **Reproduz com baga doce** (ou
  luminosa); o filhote herda a variante, **confia** (não foge
  do jogador) e persiste no curral. Amarrável com corda.
- Texturas dos arquivos do David em runtime
  (`entity/fox/fox`, `entity/fox/snow_fox`) com fallback
  procedural próprio; voz procedural + pacote
  (`entity/fox/ambient`).

## IDs / tiles / save
- Blocos 3200–3299 e itens 3200–3299: **nenhum usado**.
- Tiles placeholders **1259–1264** (6: corpo/rosto/cauda das
  duas variantes); atlas final 1265 camadas.
- Curral kind 15, extra ALG1 tag 6 (variante/item/confiança),
  código de corda 16.
- Save envelope condicional **v121** (RAP1/RAPF) só quando há
  raposa no curral ou amarrada; sem claim o arquivo sai como
  antes, sem forçar legado.

## Como testar na tela
1. Vá a uma taiga nevada (neve no chão) de dia: grupo de
   raposas brancas dormindo/passeando; numa floresta fria,
   vermelhas. Algumas seguram item na boca.
2. Aproxime-se: foge. Segure baga doce: ela se aproxima.
   Alimente duas com baga: filhote nasce e **não foge** de
   você ao crescer.
3. Jogue uma baga doce perto de uma raposa com pena na boca:
   ela troca e larga a pena. Mate uma segurando item: dropa.
4. De noite, solte galinha/coelho perto: ela salta e caça.
   Perto de rio/lago com peixe, idem.
5. Salve com filhote confiante por perto e reabra: variante,
   item da boca e confiança voltam.

## Limitações
- Sem bioma taiga comum: a vermelha usa a faixa fria
  temperada (temperatura < 0,45) de floresta/planície.
- Raios/tempos aproximados do clássico; sem pathfinding
  próprio (pula degrau de 1 bloco como os demais passivos).
- Não defende o jogador, não caça filhote de tartaruga e não
  foge de urso polar (não existe no jogo).
- Recortes de textura da folha são aproximados; conferir na
  tela com o pacote instalado.
