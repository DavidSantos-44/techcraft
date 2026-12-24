# Bagas luminosas — candidato independente QA

Referência auditada previamente por inscrição oficial Java 1.21.1,
mappings e dados, sem incluir código, PNG, modelo, loot nem som Mojang
no repositório. Verificação opcional do carregador usa o JAR local do
jogador, não requer baixar ativos:

`TECHCRAFT_TEST_VINE_JAVA=<jar local> cargo test --locked --test dot_bagas_luminosas luminous_vine_real_local_reference_1211 -- --ignored --nocapture`.

- Item 792, nutrição 2, saturação 0,4, pilha 64. Estados 887–940:
  cabeça age 0–25 × berries, corpo × berries. Sem novo formato de save.
  Textura original local: quatro variantes de modelo pelo booleano
  berries, mais item; cinco camadas anexadas após as anteriores. Loot
  local: berry true deixa uma unidade, false nada (sem bônus Fortuna).
- Cabeça sorteia idade 0–24 na colocação. Apoio aceita outro trecho ou
  face inferior cheia; forma parcial é recusada a menos que a face
  inferior inteira seja representada. A água não vira suporte.
- Cresce para baixo em célula de ar, idade <25, chance 10% por random
  tick selecionado e 11% de fruta no novo trecho. Cabeça anterior
  vira corpo e conserva fruta. Corpo vira cabeça sorteada quando perde
  o trecho abaixo. O scheduler e RNG são próprios, não alegamos
  equivalência temporal global. Sem geração natural neste ramo.
- Colheita remove fruta, cai uma baga; farinha de osso põe fruta e não
  alonga; tesoura na ponta sem fruto leva a idade25; ferramenta não
  perde desgaste em tentativa repetida. Emissão 14 com fruta, 0 sem.
  Perda de apoio derruba coluna e conserva drops antigos uma só vez.
  Relight é em lote por coluna, preservando costura de chunk; nenhum
  trabalho a cada frame sem intervenção/random tick selecionado.
- Pistão comum terminal reutiliza o caminho de planta destrutível
  (PushReaction.DESTROY), preservando estado antigo para o loot.
  A variante aderente de mel/sticky ainda não é ampliada.
- Colheita usa a equivalência de evento já auditada
  cave_vines.pick_berries -> sweet_berry_bush.pick_berries, apenas
  arquivo local. Outros sons de trepadeira e de corte aguardam evidência
  na instalação local; não reproduzimos pedra nem inventamos arquivos.
- Poses e regras de raposas/alimentação de mobs, variante de caminho
  completo de colocação e integração de geração em lush caves
  permanecem pendentes. O bioma equivalente ainda não está representado.

O exemplo `dot_qa_bagas <pasta-nova>` prepara uma única cena com bagas
doces e luminosas, suprimentos e fome, e recusa sobrescrever qualquer
pasta existente. Pode entrar numa próxima prévia geral sem pacote
individual.

Testes de gameplay executam o App headless, sem launcher, build/artefato
geral, updater ou mundos pessoais.
