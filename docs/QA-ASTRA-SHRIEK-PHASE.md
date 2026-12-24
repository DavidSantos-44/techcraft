# Fase natural do gritador — QA Cidade Ancestral

Base ac535057fb97489c89e0d4e28970a825f4c812ed. Sem alteração na versão
DVXL global, IDs, geração de ruínas, IA ou algoritmo de busca do guardião.

## Fatos primários Java 1.21.1

Inspeção factual do servidor Mojang autenticado por SHA1
`59353fb40c36d304f2035d51e7d6e6baa98dc05c` e mappings oficiais
`03f8985492bda0afc0898465341eb0acef35f570`, bytes temporários removidos.
Métodos `SculkShriekerBlockEntity.tryShriek/shriek/tryRespond/trySummonWarden`,
`SculkShriekerBlock.tick/onRemove`, `WardenSpawnTracker.tryWarn`,
`Warden.applyDarknessAround` e `MobEffectUtil.addEffectToPlayersAround`.
Nenhum código-fonte, arte, som ou classe Mojang incluído no repo.

- No início: aviso do rastreador (máximo4, cooldown200, decaimento12000),
  SHRIEKING=true e agenda 90 ticks. O aviso do BE é persistido em
  `warning_level`. Não há Warden nem trevas adicionadas nesse início.
- Tick90: limpa SHRIEKING e chama resposta, só se CAN_SUMMON, dificuldade
  diferente de Peaceful, gamerule de Warden e warning>0. Tenta invocar
  somente no aviso≥4; 20 tentativas, raio XZ5/Y6, ON_TOP_OF_COLLIDER.
  O veto Warden próximo (caixa 48×48×48) é no rastreador **antes** de
  iniciar, não um segundo veto arbitrário na resposta.
- Trevas na resposta: raio estrito40, 260 ticks, jogadores survival/
  adventure elegíveis; não renova o efeito já com ≥200 ticks restantes.
- Exceção de remoção: `onRemove` enquanto SHRIEKING e troca de bloco
  chama `tryRespond` imediatamente, antes de remover o BE. Logo quebrar
  durante a fase não cancela o Warden. Colocado/spread não têm CAN_SUMMON.

## Recorte implementado

Uma única fase possível com cooldown200>90: origem natural positiva,
aviso capturado, restantes1..90. FAS1 opcional após NAT1/CQA1, apenas
no envelope CTS1. Valida estado real do bloco e origem determinística,
tracker no mesmo relógio (`intervalo=110+restantes`,
`decaimento=11910+restantes`, warning igual), posição única e limites.
O save CTS1 antigo sem FAS1 mantém contadores e guardião, sem inventar
fase a partir de warning4. Leitor antigo não entende e recusa a extensão.
Trevas antigas até240 continuam válidas; nova duração260 comprovada.

No tick90, a mesma chamada existente `Guardiao::nascer` cria o guardião
com idade0/emergência intacta. Não reimplementamos as 20 tentativas de
Java: algoritmo de posicionamento e IA do Astra continuam aproximados.
Dificuldade/gamerule, seleção de jogador multiplayer, sons específicos
na resposta e duração da emergência não foram reescritos; não afirmar
paridade total. O App usa o alvo survival que já passava para o tick;
na remoção imediata World não possui o jogador, então trevas usam sua
última amostra elegível no App. O spawn ocorre no próprio set_block/
quiet; o cue reaproveitado ocorre no próximo tick (não é estado salvo).

Gate: tick89=0, tick90=1; save tick37/reabre/restantes53; efeito260
radial, dois caminhos de remoção e recolocação sem autorização, sete
caudas com CRC válido recusadas, CTS1 legado warning4 sem resposta
inventada, App real; regressões anteriores e feature-off permanecem.
