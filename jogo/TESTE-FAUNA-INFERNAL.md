# Teste — Fauna infernal (porte do PR #155 do Astra)

Roteiro curto para conferir na tela. Nada aqui é aprovação até
você ver rodando.

## Piglin
1. Sem nenhuma peça de ouro, aproxime-se de um piglin no
   bastião: ele persegue e bate.
2. Vista **qualquer** peça de ouro (capacete, peitoral, calça
   ou botas): ele fica neutro.
3. Com ouro vestido, abra um baú perto dele (raio ~18) ou
   minere ouro/pedra negra dourada: ele irrita por ~30 s mesmo
   com ouro.
4. Calmo, largue um lingote de ouro no chão perto dele: ele
   pega, examina ~6 s olhando para você e devolve um item da
   tabela clássica (pérola ~4,4%, poção de resistência ao
   fogo, quartzo, flecha espectral etc.).
5. Lanterna de alma perto dele faz ele fugir; zoglin também.
6. Traga um piglin para fora da dimensão infernal: em ~15 s
   ele zumbifica.

## Bruto
- Bate 13 de dano, ignora ouro, não escamba.
- Ao morrer pela sua mão, ~8,5% de dropar machado de ouro.

## Hoglin / zoglin
- Hoglin nasce no infernal (spawn determinístico por região),
  HP 40, bate 9 com empurrão forte.
- Fungo distorcido plantado perto faz ele fugir (dá para
  cercar a fazenda com ele).
- Reproduz com fungo carmesim; filhote foge de você e segue
  o adulto.
- Fora do infernal por 15 s vira zoglin, que ataca tudo que
  estiver perto (inclusive outros mobs); piglins fogem dele.

## Strider
- Nasce sobre lagos de lava no infernal, anda/flutua na lava.
- Fora da lava anda devagar e treme.
- Sela + vara de fungo distorcido na mão guia pela câmera;
  **Control desmonta** (Shift continua correndo, F11 tela
  cheia).
- Reproduz com fungo distorcido; dropa linha.

## Itens novos
- Fungo distorcido (nasce nas manchas de fungo do infernal,
  metade delas), vara de fungo distorcido (vara de pescar +
  fungo), machado de ouro, flecha espectral (4 flechas + pó
  de pedra luminosa = 2; acerto acende brilho de 10 s no mob),
  carga de fogo, tijolo do nether (escambo).

## Save
- Hoglin/strider no curral ou amarrados, itens novos e fungo
  plantado disparam o envelope condicional v124; sem nada
  disso o save continua no formato anterior.

## Limitações conhecidas
- Livro/botas do escambo vêm com Proteção (não há velocidade
  da alma no jogo ainda).
- Fuga de "fogo de almas" usa lanterna de alma (não há bloco
  de fogo/tocha/fogueira de alma).
- Filhote de strider segue o adulto colado, não vai no
  pescoço.
- Estábulo do bastião ainda não povoa hoglin; o spawn é o
  natural do infernal.
- Ira/escambo/conversão/brilho são transitórios: não
  persistem ao fechar e reabrir.
