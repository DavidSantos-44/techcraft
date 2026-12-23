# Lava Nether V113: escopo real do processo e sessão dedicada

Base Geral24 `de89b9436563ee93e5e8bd8e66a7f83af32307d0`;
prova anterior V113 `e4dabee2b47df5160264f8ea4e6f4a56816c54dc`.
A regra nominal de sete níveis e codec NLV1/NLVF permanecem os mesmos.
Não há AVN1 nem progresso de avanços artificial.

- Só a feature `qa-nether-lava-save` + binding real de modo **T** + marcador
  próprio `qa-lava-v113-root.txt` permitem registro estendido. A primeira
  consulta congela a seleção: inicialização antes de binding falha
  fechada, jamais reconstrói ClassTable com outro layout. T sem marcador,
  N/S/normal e execução sem feature conservam o registro antigo.
- A extensão conserva 0–940 e reserva o intervalo 941–974 (sem
  reivindicá-lo), acrescentando somente 975–981. O inseridor de chunks
  e setters não admitem os novos IDs fora de um Nether marcado; RLE
  nativo recusa IDs desconhecidos. V113 raw é recusado fora T.
- Sessão de disco dedicada em `mundos/qa-lava-nether-v113/mundo.dvxl`
  requer root real, dois marcadores, seed113975981 e exatamente um
  Nether marcado. Verifica canonical path, links/reparse e fonte
  antes de gravar; save/reader comuns recusam V113 mesmo em T.
  Nenhuma migração/downgrade de partida comum.
- `--techcraft-lava-v113-prepare` existe somente na build QA e cria
  uma cena nova, nunca sobrescreve. `--techcraft-lava-v113-probe`
  exercita a biblioteca/codec e balde em processo real antes de render,
  sem procurar recursos Java nem criar logs. Fixture inicial seca,
  uma fonte de lava por balde; espalha 7, salva/reabre, recolhe e seca.
- Matriz Python cria pacote sintético com hash do executável real,
  binding Geral24 e marcador; o .jar sintético serve apenas à
  validação de caminho do binding, não é asset nem referência de
  comportamento Java. Nenhuma publicação, updater ou arquivo pessoal.
- **Não integrado ao App, modo T do pacote atual ou Geral25**:
  esta etapa é pré-requisito do caminho seguro. O App futuro deve
  abrir/gravar somente via Session dedicada e preservar todos os
  extras/dimensões; prova de geometria/render e desempenho no Acer
  seguem pendentes.

Evidência local de processo: registry 941 OFF / 982 T, class emission
0/1, legacy V16 1016 B SHA256 c270c5367fb7dcb93286312686a22cebe131f0f147674b3c654033f7c1082254
idêntico entre escopos; dois reopens e bytes V113 exatamente iguais após
ciclo completo. O replay recusa root ausente, mundo errado, binding
errado, lookup precoce, overwrite, raw RLE, oito footers, seed,
caminho e downgrade.
