# Vesper #198 — compatibilidade nativa isolada

Candidato separado da main aprovada; a feature `visual-morcego-astra` é opt-in.
`qa-vesper-app-proof` apenas registra uma apresentação real no executável de
teste (não pertence ao perfil normal e não é uma prévia distribuída).

O rig Vesper, incluindo sculpt, palette procedural, shaders, instâncias, animação,
LOD e benchmark, permanece idêntico ao head aprovado
`bb0ba2694747ffc20101c5947fe4d7b8189604da` do PR #198. Não foi importada
arte do Minecraft. O material original do rig é gerado por código. A folha da
bancada BTQ1 existente continua obrigatória no caminho gráfico original,
carregada só da instalação/arquivo local autorizado; a prova usa folha
sintética de cor uniforme criada exclusivamente no runner.

A trajetória/yaw do nativo permanece a de `bac744faca21d2b6dad26695746893fbd62adbf9`
(`bat_native.rs` blob `6845f80a3bb6c4957ca1be4c13f33686c61d268f`).
O PR aprovado alterava a curva de voo e preservava o yaw na soltura, mas essas
alterações não são necessárias para o rig e NÃO foram portadas. Ele também
desativava a alocação da folha local, apesar de o carregamento gráfico BTQ1
exigir a camada; esse bloqueio foi evitado preservando a admissão/atlas/fallback.
O renderizador só é criado quando a camada nativa foi admitida e só recebe
o dono BTQ1 assinado, existente, com o ID nativo correto. O cache visual é
reiniciado a cada abertura e descartado no menu. Não muda spawn, colisão,
movimento, save, ID, inventário ou propriedade. O acesso permanece a bancada
existente em T, nunca o mundo comum. O arquivo BTQ1 e seu leitor são idênticos.

Gates:
- Hashes de 5 blobs do rig e identidade dos arquivos de simulação e codec;
  uma trilha de estados nativos/BTQ1 é comparada byte a byte com o leitor
  executado no checkout anterior exato, nos perfis visual off e on.
- Estados nativos de repouso, soltura provocada, voo, nova aderência e perda
  de suporte; trajetória e yaw antigos; cada estado reabre pelo codec BTQ1
  e o leitor comum recusa o envelope.
- Draw e leitura de pixels reais do rig vinculado aos estados nativos,
  diferenças de poses e ausência de pixels residuais no frame vazio;
  benchmark/geometry approved na configuração correspondente.
- Perfil consolidado inteiro com a feature isolada e verificação sem teste
  com e sem ela.
- Fixture descartável T com os executáveis identificados de fato, sala
  BTQ1 e controle de outra fauna gerados pelos exemplos existentes.
  Launcher de janela sem argumentos, menu real, primeira linha efetiva e
  apresentação do rig real depois da alocação nativa. Sem alteração dos
  saves de entrada pela prova gráfica; a prova nativa existente, intacta,
  exercita a abertura, despertar, voo, cold, combate, ausência de loot/XP
  e remoção, sem modificar o save do outro mundo.

Os resultados automáticos não constituem aprovação de tela de David. A
aparência aprovada do rig foi mantida, mas a trajetória/yaw anteriores
alteram o timing dos movimentos em comparação ao draft #198; um reteste
visual de voo, teto, repouso, despertar e reabertura é indispensável antes
de qualquer eventual integração. Sem afirmação de paridade Java ou FPS no
Acer. Não há nova prévia, merge, publicação da main, ID normal ou asset externo.
