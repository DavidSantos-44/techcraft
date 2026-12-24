# Avanços de reprodução e domesticação (QA)

Referência auditada: dados originais da versão Java 1.21.1, cliente oficial
verificado por SHA-1 30c73b1c5da787909b2f73340419fdf13b9def88. Nenhum byte
original é distribuído nesta branch.

- A reprodução sem condições é observada somente quando os pais alimentados
  pelo jogador geram um filhote verdadeiro; os toques, corações, criação
  bloqueada, ovos comuns e simples inserção de entidades não contam.
- Para as condições de espécie, só aceitamos o predicado de tipo do
  filhote (vaca, coguvaca, porco, ovelha, coelho, galinha e abelha).
  Os demais critérios, inclusive os 18 ainda não implementados, seguem
  pendentes e não completam o desafio de todas as 25 espécies.
- Domesticação sem condições observa a transição bem-sucedida de lobo ou
  cavalo, não tentativas frustradas ou comandos sentar/levantar.
- Sem nova versão de save, sem habilitar avanços nos mundos comuns.
  O fixture isolado valida pagamento de XP sintético e persistência;
  o valor original dos avanços é lido da instalação local.
