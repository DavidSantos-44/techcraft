# Segunda tarefa do dot — protótipo de navegação voxel

Cole isto na conversa com o dot. Se ele aceitar arquivos, anexe
`revisao-gpt-navegacao-resumo.md`.

---

Sua segunda tarefa: construir o **protótipo headless da navegação
voxel** do TechCraft, em Rust, sem gráficos, sem janela, sem
dependências pesadas. É a base que vai mover manadas, predadores,
aldeões e monstros pelo mundo gerado. Outro agente integra ao jogo;
você entrega o protótipo, os testes adversariais rodados de verdade e
o relatório. Sua entrega anterior, o simulador do ecossistema, foi
revisada e aprovada — mantenha o mesmo padrão de honestidade: número
não rodado é hipótese rotulada, critério que não passar é entregue com
análise.

## O que construir

1. **Mundo voxel de teste**: chunks de 16×16 com altura 256, blocos
   sólidos, ar, água, cercas, lajes e escadas, gerado por fixtures e
   por seeds procedurais. Edição de bloco em runtime com eventos.
2. **Grafo de superfícies caminháveis esparso e multicamada**: nós só
   onde há suporte e espaço para o corpo, várias superfícies na mesma
   coluna X/Z (caverna sob ponte, telhado, andares). Três níveis:
   superfícies → regiões conectadas no chunk → portais entre chunks,
   com caminho interno comprovado entre portais.
3. **Perfis de locomoção por espécie**: largura, altura, degrau, salto,
   queda segura, profundidade de vadear, natação, custo de água.
   Grafo geométrico único filtrado pelo perfil; aresta impossível não
   existe. Custo de aresta ≈ tempo/esforço.
4. **Busca**: A* local, HPA* entre chunks, weighted A* para fuga,
   Dijkstra limitado para saída e área segura. Resultado explícito:
   completo, parcial, inalcançável provado, orçamento estourado —
   nunca confundir os dois últimos. Scheduler central com prioridades
   (fuga, combate, preso, manada, aldeão, fundo), buscas interrompíveis
   em lotes, caches de corredor, local e negativo com revisão do mundo.
5. **Atualização incremental**: bloco colocado/removido invalida só a
   região afetada, com snapshots versionados e IDs com geração; a
   colisão física bloqueia na hora, mesmo antes de o grafo atualizar.
6. **Movimento**: controlador cinemático com AABB varrida, gravidade,
   degrau, salto, queda, vadear e nadar com margem de saída validada;
   steering por amostragem de direções candidatas com memória do lado
   de desvio, progresso monotônico de waypoint e esperar como opção;
   frequências desacopladas (física 60 Hz, steering 20–30 Hz).
7. **Manada**: líder lógico planeja, seguidores mantêm separação e
   coesão e só pedem rota própria se perderem o corredor; gargalo com
   reserva de passagem por direção; spatial hash com teto de vizinhos.
8. **Fuga**: destino alcançável que maximiza segurança (distância da
   ameaça, oclusão, proximidade da manada, tempo, risco), nunca só
   correr para o lado oposto. Recuperação de preso em escada de tempo;
   armadilha legítima continua prendendo, sem teletransporte, sem
   salto mágico, sem desligar colisão.
9. **Percepção barata**: visão em funil (candidatos espaciais,
   distância e campo, raycast DDA só nos relevantes, com teto),
   audição por eventos com raio, olfato por rastros discretos.
10. **LOD de IA**: 48 agentes completos, 80 reduzidos, 128 abstratos,
    com histerese e promoção por visibilidade/combate/interação;
    simulação abstrata respeita confinamento — animal em cercado não
    vaza quando o jogador se afasta.

## Testes adversariais obrigatórios (rodar e reportar)

- Valeta com uma única sequência de degraus de saída: sai sem teleporte.
- Armadilha sem saída por 120 s, inclusive trocando de LOD: zero fuga.
- Doze animais numa passagem de um: todos atravessam, sem deadlock;
  dois grupos em sentidos opostos idem.
- Parede construída no meio da rota ativa: zero travessia ilegal,
  bloqueio no próximo tick físico.
- Rio com ponte, raso, fundo e margem sem saída: rota por espécie.
- Caverna sob superfície no mesmo X/Z: nenhuma conexão vertical falsa.
- Predador e presa separados por cerca: persegue sem atravessar.
- 48 agentes fugindo ao mesmo tempo: scheduler dentro do orçamento.
- 256 agentes nos LODs: desempenho estável, memória limitada.
- Diagonal apertada sem cortar quina; escada com teto baixo rejeita salto.
- 100 edições de bloco por segundo: atualização agrupada e limitada.
- Bloco removido sob o animal: queda física correta.
- Propriedades contra A* de referência no grafo completo: toda aresta
  executável pelo perfil, nenhum caminho atravessa sólido, HPA* nunca
  declara impossível onde há conectividade conhecida, atualização
  incremental equivale à reconstrução completa, mesma seed reproduz.

## O que entregar

1. Código Rust em módulos (grafo, construtor, regiões, portais, busca,
   scheduler, cache, incremental, percepção, steering, manada, LOD,
   controlador físico), determinístico por seed, com testes.
2. Resultados reais dos testes acima, com números: sucesso de rota,
   tempo preso, latência de pedido crítico e normal (p50/p95/p99),
   custo em ms por frame simulado com 48/96/256 agentes, memória do
   grafo por chunk e no total.
3. Relatório em pt-BR: arquitetura, decisões e alternativas rejeitadas,
   falhas encontradas e correções, limites conhecidos, e o contrato de
   integração para o outro agente (interfaces, frequências, orçamento,
   o que o jogo precisa fornecer: bioma, corredores reais, eventos de
   edição, projeção de entidades).
4. Critérios: zero travessia ilegal, zero teleporte, zero fuga de
   armadilha, sucesso ≥99% em rota alcançável, tempo preso involuntário
   abaixo de 1% do tempo de movimento. Se algum não passar, entregue
   com a análise do porquê.

Regras do projeto valem como antes: nenhum asset de terceiros, 180 FPS
na GTX 1650 como requisito com custo estimado de tudo, excelência sem
prazo, nada publicado sem aprovação do David.
