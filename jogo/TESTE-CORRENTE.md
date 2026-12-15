# Corrente física dos rios naturais

Esta rodada é baseada na prévia de rios #25 e só adiciona transporte
físico coerente com o sentido da superfície gerada. Uma célula só
recebe empurrão quando há água conectada a jusante na mesma altura
ou um bloco abaixo. Rocha e vizinho não carregado não criam alvo
para a corrente; fonte de balde e mar/lago sem marca mantêm a regra
anterior. A queda conserva a velocidade vertical da física existente.
É uma regra da camada superficial, não simulação volumétrica.

Abra **QA corrente larga** na prévia. Desligue o voo, entre numa
parte rasa do rio, solte o controle e observe o deslocamento. Solte
um item com Q e confira se viaja no sentido indicado pela superfície.
Não use a água parada como confirmação de corrente. A segunda cena,
**QA corrente na neve**, permite repetir perto da queda.

Em 5 recortes gerados, 541 células naturais de superfície sem queda:
controle 212 empurravam a jusante, 22 no sentido oposto, 68 laterais
e 239 sem força. Candidato: 522 empurravam a jusante e 19 ficaram
sem passagem válida; zero força a montante ou puramente lateral
à direção (produto escalar zero). O teto de força horizontal é
1,1 bloco/s, sem aumentar o número de jobs ou mudar o render.
Estes números são da VM e não medem FPS ou comportamento Vanilla.

Microbenchmark ABBA, 491.520 chamadas por rodada, 229 pontos no rio:
P95 de 207–224 para 95–102 ns/célula na VM. No ar, 39–44 ns,
dentro da variação. Não representa custo global nem GPU.
