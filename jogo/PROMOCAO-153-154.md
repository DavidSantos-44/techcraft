# Promoção QA → normal: Câmaras de Desafio (#153) e Cidade Ancestral (#154)

Estado: código promovido nesta branch; aprovação é a tela do David
(teste verde ≠ aprovação). O executável da prévia geral G33+ compila
com `qa-camaras,qa-cidade-ancestral` (as duas); o modo QA/T e as
cenas assinadas continuam existindo sobre o mesmo código.

## O que mudou

- **Geração normal determinística por seed** (`generation.rs`): as
  duas estruturas carimbam no `generate_chunk` comum, depois de
  caverna/mina/masmorra e antes da luz inicial. Custo: um hash de
  região por chunk (câmara) e um hash de distrito com saída rápida
  fora do raio de 80 blocos (cidade); nada por frame. Chunk editado
  nunca regenera, então mundo antigo não ganha estrutura sobre a
  edição do jogador; chunk novo do mundo antigo gera com estrutura.
- **Raridade** (planos existentes, para não invalidar cena/save QA):
  câmara 1 candidata por região de 16×16 chunks, cota y 32..59;
  cidade 1 centro por distrito de 40×40 chunks, cota y 22..33.
- **Entrada da câmara**: porta sul da galeria + corredor enterrado
  de 8 blocos no chunk vizinho (fim em rocha natural, sem saída
  para a superfície), como a entrada soterrada clássica. A cidade
  já tinha galerias de caverna ligando ao distrito.
- **Loot ponderado determinístico**: cofre comum/eclipse por tabela
  (núcleo denso e moldes fluxo/parafuso só no eclipse, raros;
  frasco de presságio no comum) sorteado por (seed, sala, aberturas
  anteriores); baú da cidade com botas Passo velado + fragmento
  garantidos e 4 rolagens (moldes silêncio/corado raros). O saque
  fixo legado da cena QA (`Ciclo::abrir`) continua para a cena T.
- **Save**: envelopes CAM1/CTS1 viram o formato normal dessas
  estruturas (sala/cofre/avisos/gritador natural/guardião persistem;
  chunk gerado não editado regenera idêntico e não precisa de
  envelope). Save antigo sem envelope abre igual; save com envelope
  só abre em executável com as features (o da prévia G33+ tem).
- **Launcher** (`launch_root.rs`): manifesto G33+ aceita o binário
  com as duas features nos modos N e T (mesmo exe, `sha256_qa`
  opcional para exe QA com extras) e standalone na pasta do exe.
  Manifesto ≤32 mantém a identidade dual antiga (binário Astra
  recusado no N). Perfil parcial (uma feature só) continua recusado
  fora do manifesto.

## Pendências registradas (não falsificadas)

- Bússola de recuperação: o item não existe no registro; não entrou
  no saque da cidade. Mapa do cartógrafo para as duas estruturas:
  sem sistema de mapa com alvo hoje.
- Breeze continua adaptação provisória da arena (MobKind próprio
  não existe); bogged já é MobKind normal. Guardião é único por
  mundo (clássico permite vários fora do raio de 48 do gritador).
- Plantas: câmara é 1 chunk (clássico é complexo multi-sala);
  cidade é o plano compacto do PR #154.
- Avisos são do jogador local único (singleplayer); sem rastreador
  por jogador remoto porque não há multiplayer.
