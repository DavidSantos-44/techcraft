# Bagas doces — bancada isolada de flora

Referência auditada no cliente Java 1.21.1 oficial e mappings, hashes SHA-1
`30c73b1c5da787909b2f73340419fdf13b9def88` /
`2244b6f072256667bcd9a73df124d6c58de77992`. Sem código, modelo, PNG, tabela
ou som Mojang embutidos. A instalação local fornece a arte em tempo de
execução. Modelos locais por age 0–3, quatro camadas e uma de item anexadas
após a última camada anterior, sem renumerar. Grão/comida ID791, blocos
883–886; 833–882 e IDs dos outros candidatos continuam reservados. Não
há mudança de versão/formato de save.

- Plantio no equivalente existente de #dirt ou farmland (terra, grama,
  arada), sem requisito de luminosidade; não fabrica chunk frio. Vida
  vegetal não faz cubo sólido. Outras variantes de terra Java ainda não
  estão representadas. A seleção segue as caixas 3–13 por 0–8,
  1–15 por 0–16 e inteira na idade 3 (unidades de 1/16).
- A cada random tick selecionado: chance 1/5 e luz >=9 no bloco acima,
  crescimento de 1 idade até 3. Farinha de osso aumenta uma idade sem
  requisito de luz. Cadência global de random ticks usa o scheduler
  TechCraft, não é alegação de equivalência de RNG.
- Clique nas idades 2/3: colhe 1–2 ou 2–3, respectivamente, e volta à
  idade 1. Fortune só na quebra (tabela local uniforme com bônus;
  estágios 0/1 não dropam), declínio por explosão na tabela local. Farinha
  na idade 2 cresce; na 3 colhe sem gastar farinha.
- Item: fome 2; saturação 0,4; pilha64, consumo pelo caminho já existente.
- Contato do jogador: idade 0 freia sem ferir; demais freiam e ferem
  somente no deslocamento horizontal >=0,003 por tick, 1 HP bruto.
  Multiplicador 0,8/0,75/0,8. O motor TechCraft aplica a partir do
  contato do frame anterior, com janela de dano local de 10 ticks
  equivalente ao timer já usado pelo cacto, sem alegação de física
  temporal idêntica. Reusa a varredura de células do cacto, não duplica
  consulta do jogador. Mobs e imunidades específicas raposa/abelha,
  dano e atrito durante montaria, uso alternativo de colocação,
  pistão e distribuição natural ainda pendentes.
- Sons verificados na inscrição Java: SWEET_BERRY_BUSH_BREAK, PLACE,
  PICK_BERRIES e PLAYER_HURT_SWEET_BERRY_BUSH. Os stems também foram confirmados no índice oficial 17 SHA-1
  c1feca4b523888876f22164a64feb377e463085f; usa apenas arquivos locais.
  Recurso faltante fica silencioso. SoundType.v usa GRASS_HIT,
  GRASS_STEP e GRASS_FALL; reaproveita os mesmos eventos locais de grama.

Teste apenas no ramo QA, sem launcher, sem updater e sem geração comum.
A prova do modelo/loot real requer JAR local autorizado e nunca copia
dados para o repositório:
`TECHCRAFT_TEST_BERRY_JAVA=<jar> cargo test --locked --test dot_bagas_doces berry_real_local_reference_1211 -- --ignored --nocapture`.
