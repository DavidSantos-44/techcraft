# Revisão GPT do ecossistema — resumo do Muse (2026-12-13)

Fonte: conversa compartilhada pelo David (Tarefa 2 do pacote-gpt.md).
Resumo em palavras próprias, para a frente do ecossistema vivo.

## Ideia central
Equilíbrio não emerge de animal inteligente solto. A população regional
persistente é a fonte de verdade; animal visível é representação dela.
Ecologia existe independente de chunk carregado.

## Arquitetura
- Unidades: célula ecológica 64×64 (biomassa/habitat), região 512×512
  (população), macrorregião 2048×2048 (migração). Fronteira é
  computacional, animal atravessa livre.
- Tempo biológico comprimido (dia de jogo = 20 min reais; ano ecológico
  ~48 dias), preservando relações, não durações reais.
- Começar com duas cadeias: vegetação → ovelha/porco/coelho/galinha →
  lobo/raposa. Hostis (zumbi etc.) fora da cadeia, regra própria.

## Regulação
- Biomassa vegetal por célula com crescimento logístico e consumo;
  capacidade de suporte compartilhada entre espécies, com margem
  (usar 60–70% da produtividade), reserva de sementes para não travar
  em zero, multiplicador sazonal por clima.
- Reprodução condicionada (energia/saúde/fome/estresse/parceiro/comida)
  com supressão por densidade max(0,1−(N/K)²); excesso gera competição
  e migração, não morte automática.
- Predação por fome e saciedade, nunca caça permanente; sucesso de
  caça alvo 15–35%; resposta Holling III no modelo distante (presa
  rara fica difícil de achar, protege da extinção); carcaça persistente
  1–3 dias obrigatória para não matar além do necessário.
- Conta de sanidade: alcateia de 4 lobos consome ~31 ovelhas/ano
  ecológico se só comer ovelha — calibrar densidade de predador pela
  reposição da presa, por região.

## Comportamento
- Manada com identidade, área, destino coletivo, líder de movimento,
  vínculo mãe-filhote; estados pastar/beber/deslocar/descansar sem
  sincronizar todo mundo; medo propagando com atraso 0,2–1,2 s.
- Boids simples + navegação de terreno; caça com seleção de presa por
  vulnerabilidade/distância/isolamento, velocidade com energia.
- Jogador não é ameaça universal: habituação, distância de fuga por
  comportamento dele, memória de agressão de dias.
- Extinção local permitida; recolonização por imigração com corredor,
  nunca spawn do nada.

## Desempenho e persistência
- LOD ecológico por distância com histerese; teto ~256 fauna
  materializada, IA completa ~48; orçamento ~0,65 ms/frame.
- Manada abstrata persistente (contagens, energia/fome médias) que
  materializa/desmaterializa sem duplicar, sem resetar idade/fome/
  gestação, sem aparecer no campo de visão. Conservação populacional
  exata: N = inicial + nascimentos − mortes + imigração − emigração.
- Navegação hierárquica em superfícies caminháveis; animal preso em
  armadilha do jogador continua preso (sem teletransporte).

## Testes e calibração
- Simulador headless com o mesmo código do jogo, antes da IA visual.
- Matriz: equilíbrio 10–100 anos × 100 seeds, sazonalidade, colapso,
  seca, caça intensiva, 10 mil ciclos de LOD, perturbações (remover
  50–90% das presas etc.), critérios quantitativos (zero extinção
  global em habitat bom, população 50–95% de K, zero duplicação).
- Calibrar em ordem: vegetação → um herbívoro → competição → um
  predador → migração → estações → jogador → LOD → desempenho;
  perturbar parâmetros ±10–30% para não depender de ajuste fino.
