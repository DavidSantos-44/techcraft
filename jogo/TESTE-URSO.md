# Urso polar (frente muse/urso-polar, base e9cdc24)

## Já existia
Taiga nevada (temperatura < 0,28) com neve/gelo na superfície
e oceano frio com gelo gerado na superfície da água, raposa
(caça/fuga), salmão/bacalhau na frota do bacalhau, corda/trela
e persistência de animais no curral. Não havia urso polar, nem
bioma "planície nevada"/"oceano congelado" como rótulo, e a
raposa não fugia de urso.

## Implementado nesta frente
- **Urso polar HP 30, neutro**, teto 4: nasce na **taiga
  nevada** (a planície de gelo do mundo) e no **oceano
  congelado** (oceano/oceano profundo com temperatura < 0,28,
  sobre o gelo da superfície). Adulto sozinho (65%) ou com
  **1 filhote (20%) / 2 filhotes (15%)**; o filhote segue o
  adulto e não ataca.
- **Defende o filhote**: adulto com filhote por perto ataca o
  jogador que chega a até 10 blocos do filhote, quem fere o
  filhote (jogador ou mob) e revida quem o fere. Sozinho e sem
  provocação, é calmo mesmo com o jogador colado.
- **Caça raposa e salmão** num raio de 16 (só salmão da frota,
  como no clássico); a **raposa agora foge de urso** além de
  lobo. Golpe de 6 (a casca escala por dificuldade), **fica em
  pé ao atacar** (modelo levanta o tronco e as patas da
  frente).
- **Nada** flutuando com a cabeça fora d'água e sobe a margem
  pulando. **Não reproduz com comida** (clássico). Dropa
  **0–2 bacalhau cru e 0–2 salmão cru**; filhote não dropa.
- Amarra com corda e persiste no curral; textura
  `entity/polar_bear` do pacote do David em runtime com
  fallback procedural próprio; voz própria (ambiente do
  pacote ou sintetizada grave).

## IDs / tiles / save
- Blocos/itens 3300–3399: **nenhum usado** (usa peixe
  existente).
- Tiles placeholders **1265–1267** (3: corpo/rosto/pata) no
  fim do atlas da base (1265); atlas final **1268** camadas.
- Curral kind 16 (sem extra: idade do filhote vai na linha),
  código de corda 17.
- Save envelope condicional **v122** (URS1/URSF) só quando há
  urso no curral ou amarrado; sem claim o arquivo sai como
  antes, sem forçar legado (v117 segue reservado).

## Como testar na tela
1. Vá a uma taiga nevada ou oceano congelado de dia: urso
   branco passeando, às vezes com filhote(s) atrás.
2. Aproxime-se do adulto sozinho: ele ignora. Aproxime-se do
   **filhote**: o adulto vem em cima de você e bate **em pé**.
3. Bata no adulto: ele revida. Solte uma raposa perto: ela
   foge dele e ele caça. Perto de salmão na água, ele nada e
   morde.
4. Ofereça salmão/bacalhau na mão: nada acontece (não
   reproduz). Mate um adulto: dropa peixe cru.
5. Amarre um urso, salve e reabra: ele continua lá.

## Limitações
- Sem bioma planície nevada/oceano congelado como rótulo: a
  planície de gelo é a taiga nevada e o oceano congelado é o
  oceano frio (temperatura < 0,28) com gelo na superfície.
- Raios/tempos/percentuais aproximados do clássico; sem
  pathfinding próprio (pula degrau de 1 bloco como os demais).
- Filhote segue o adulto mais perto (sem vínculo mãe/filho
  persistido); adulto defende qualquer filhote no raio.
- Recortes de textura da folha são aproximados; conferir na
  tela com o pacote instalado.
