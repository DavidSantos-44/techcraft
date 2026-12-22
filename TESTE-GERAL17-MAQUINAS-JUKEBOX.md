# Convergência QA Geral 17: máquinas + toca-discos

Base: máquinas 2b25731, jukebox 23ac8a8, ambas validadas no Windows.
Sem tocar main, updater, pacote, saves pessoais ou parâmetros aprovados de
água e desempenho. Referência de automação: notas oficiais Java 23w07a
(toca-discos aceita ejetor e emite 15 enquanto toca), propriedades do
JukeboxBlock Java 1.21.1 (HAS_RECORD).

- IDs: 649 jukebox, 743 bloco-item, 744–762 discos, 660–683 estados das
  máquinas e 766–767 itens. Com feature experimental-jukebox, atlas segue
  pintura, 21 camadas jukebox, 4 máquinas; sem feature, mantém atlas máquinas
  anterior. Arte e áudio Minecraft somente da instalação do jogador.
- v70 DPT1 envolve v67 JBF1, que protege o DVXL interno exato (v63 ou menor),
  inclusive SHA-256 dos bytes originais. Slots da máquina restaurados antes
  das verificações de itens-carregadores, inclusive disco que existe apenas
  em um slot. Não há migração, gravação por fora ou mudança do save v70 sem
  jukebox.
- Ejetor consome uma unidade depois de inserir disco válido na jukebox
  vazia com catálogo local; destino ocupado ou item não válido não o perde
  no chão. Observador vê mudança de HAS_RECORD (entrada/saída), não pausa
  ou término da música. O comportamento do dispensador permanece separado.
- Gate: 15 rodapés; dois reopens com música em 17 ticks e máquina pendente
  em 200 ms; CRC válido mas envelopes omitidos/corrompidos recusados e
  remoção recupera bytes v67; App cumulativo com botão/alavanca, atraso
  4 ticks, inserção, ejetor ocupado, pulsos do observador, áudio e save.
  Regressões de água/arte/sons anteriores, ambos preparadores descartáveis,
  compilação Windows com e sem jukebox.
- Lacunas: funil automático da jukebox ainda não integrado ao transporte
  App; persistência de projétil em voo não incluída nesta convergência.
