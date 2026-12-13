# Primeira tarefa do dot — simulador headless do ecossistema

Cole o briefing primeiro, depois isto. Se o dot aceitar arquivos,
anexe também `revisao-gpt-ecossistema-resumo.md` e
`revisao-gpt-navegacao-resumo.md`.

---

Sua primeira tarefa: construir e calibrar o **simulador headless do
ecossistema** do TechCraft, em Rust, sem gráficos, sem janela, sem
dependências pesadas. Ele é o laboratório onde vamos provar que o
equilíbrio populacional funciona por décadas de jogo antes de ligar
isso nos animais visíveis. Outro agente integra o resultado ao jogo;
você entrega o simulador, os números calibrados e o relatório.

## O modelo a implementar

Duas cadeias alimentares ligadas, numa região ecológica de 512×512
blocos dividida em células de 64×64:

- Vegetação (biomassa por célula) → ovelha, porco, coelho, galinha,
  vaca → lobo (ovelha, porco, coelho) e raposa (coelho, galinha).
- Biomassa por célula com crescimento logístico e consumo compartilhado
  entre espécies, reserva de sementes para não travar em zero,
  multiplicador sazonal por clima. Capacidade de suporte compartilhada,
  usando 60–70% da produtividade como margem.
- Reprodução condicionada (maturidade, energia, saúde, fome, estresse,
  parceiro, comida, estação, intervalo mínimo) com supressão por
  densidade `max(0, 1 − (N/K)²)`. Excesso gera competição e migração,
  nunca morte automática.
- Predação por fome e saciedade, nunca caça permanente; resposta
  funcional de Holling III no modelo regional; carcaça persistente de
  1–3 dias que o predador reaproveita. Um casal reprodutor por alcateia.
- Mortalidade basal pequena, velhice após 70% da vida típica, fome e
  sede após esgotar reservas.
- Tempo biológico comprimido: dia de jogo = 20 minutos reais, ano
  ecológico = 48 dias, estações de 12 dias. Parâmetros iniciais por
  espécie (maturidade, gestação, intervalo, filhotes, vida típica,
  consumo diário, valor nutricional) você propõe a partir de relações
  ecológicas plausíveis e documenta cada número.

## O que entregar

1. **Código Rust** do simulador, organizado em módulos (população,
   recursos, reprodução, predação, migração, persistência), com testes.
   Determinístico por seed. Sem GPU, sem rede, sem assets.
2. **Calibração em ordem**, um sistema por vez: vegetação isolada →
   um herbívoro → competição entre herbívoros → um predador → dois
   predadores → estações → perturbação do jogador. Para cada etapa,
   os parâmetros finais e o porquê.
3. **Matriz de testes executada de verdade**: equilíbrio 10 e 100 anos
   × 100 seeds, sazonalidade, superpopulação inicial, colapso de
   presas, seca prolongada, caça intensiva do jogador, remoção de
   50% e 90% dos herbívoros, dobro de predadores. Reporte os números
   reais que você rodou, não os esperados.
4. **Critérios de aprovação medidos**: zero extinção global de
   herbívoros e predadores em habitat adequado nas seeds normais,
   população média entre 50–95% da capacidade de referência, pico
   abaixo de 150%, biomassa média entre 35–80%, recuperação após
   redução de 50% das presas em 1–3 anos, conservação populacional
   exata (nascimentos, mortes, imigração, emigração fechando a conta).
5. **Robustez**: perturbe cada parâmetro calibrado em ±10%, ±20% e
   ±30% e mostre que o sistema não depende de ajuste fino. Se depender,
   diga onde e proponha a correção estrutural.
6. **Relatório final em pt-BR**: arquitetura, parâmetros por espécie
   em tabela, resultados por teste, falhas encontradas e como foram
   corrigidas, limites conhecidos, e o que o integrador precisa saber
   para ligar isso nos animais visíveis (interfaces, frequências de
   atualização, custo por passo ecológico medido).

## Regras desta tarefa

- Nada de inventar resultado: número que não foi rodado é hipótese e
  deve ser rotulado como hipótese.
- Extinção local é permitida e legítima; extinção generalizada por
  parâmetro ruim é bug seu para corrigir.
- Recolonização só por imigração de região vizinha com corredor, nunca
  animal surgindo do nada.
- Se um critério não passar, entregue mesmo assim com a análise do
  porquê — relatório honesto vale mais que número bonito.
