# Auditoria e reconciliação técnica da Geral26 — 24/12/2026

Autorização de David: revisar/testar adições Muse/Astra e incorporar na main somente após aprovação; aproveitar as adaptações do Astra, não refazer. Esta árvore de QA **não é aprovação nem merge**, não publica pacote, tag, release ou atualizador. Base verificada: G25 `c7060e03`, snapshot Muse `eee573251`, main `6f4263fa` na hora da revisão.

## Evidência da árvore original

- Gate independente sobre snapshot exato e workflow de teste: [51518757416](https://github.com/DavidSantos-44/techcraft/actions/runs/51518757416), quatro jobs Windows falharam na compilação dos alvos/QA (FarmRecord.extra, mesh_impl args, profundidade const atlas).
- Linux default lib: 652 green, 2 failures (compactação ItemStack e Bogged spawn fora de bioma).
- Linux G25 full combo: 4 erros na compilação de testes: fixture de sinal musical **já existente no repositório do usuário** não presente no snapshot, dois argumentos de metadados de mesh ausentes, dois inicializadores legados FarmRecord faltando.
- Linux Astra QA ambos flags: 577 green, 76 failures; envelopes CAM1/CTS1 aparecem até no mundo vazio/comum. Não ativar globalmente.
- Snapshot Muse versus G25 removeu 250 workflows históricos e uma fixture; atual não reconstitui o pacote G25. A main é ancestral antiga, portanto merge total não é integração seletiva de quatro PRs.

## Deltas locais deste recorte

1. Preservar exatamente a árvore .github/workflows de G25 e a fixture existente do usuário (não gerar, tocar, publicar ou introduzir áudio novo). Todos os alvos/checagens legados continuam disponíveis.
2. `mesh_impl` recebe metadados reais de vela/cobre; guardas de reuso comparam os dois vetores. Prova de mesh de vela e cobre com mesmos IDs, duas mudanças exatas sem reuso obsoleto.
3. Inicializadores FarmRecord legados de exemplos e testes recebem `extra: None`; para raposa/tartaruga sem metadado obrigatório, recusa na escrita e após leitura do sufixo, sem aceitar registro truncado. Validação intermediária do decoder permite ler a linha base antes do ALG1, sem reintroduzir a falha final.
4. `Option<Trim>` de um byte (nicho nonzero), mantendo o mesmo código e tabela do save. ItemStack voltou 52→48 bytes; teste de orçamento antigo continua intacto, oito testes da ferraria passaram. Isto **não** soluciona ainda a numeração/escopo do envelope de trim ou portadores ausentes.
5. [Release oficial Java 1.21](https://feedback.minecraft.net/hc/en-us/articles/27547857163917-Minecraft-Java-Edition-1-21-Tricky-Trials): Bogged natural só nos pântanos e manguezais. No terreno atual esses biomas não existem; retirar transformação indevida de Skeleton perto de lago/rios e roll extra, deixar criaturas explícitas/trials existentes. Teste original RED registrado, critério novo confirma Skeleton comum e nenhum Bogged nessa margem. Sem inventar novo bioma nem remover comportamento de combate do Bogged.

Validação local do recorte após os deltas: **655 passed / 0 failed / 9 ignored** no núcleo default. Check de todos os alvos com render,audio passou após adicionar `extra: None` a 28 inicializadores de fixtures legadas (sem mudar expectativas). Medida independente confirmou G25→Muse original ItemStack48→52 bytes e 836 camadas procedurais prefixo byte-exato; o recorte NonZeroU8 restaura 48. Guardas de atlas/recursion e adaptações dos PRs são frentes separadas.

## Não resolvido por estes deltas

Suite completa G25 após os primeiros fixes compilou, **997/1.028 green, 31 failed**, incluindo arquivo/capacidade do atlas, controles de colmeia, avanços, cardume, shulker, jukebox, vilarejo e reaberturas. V120 de bétula aparece durante carga porque reconciliação de ninhos marca chunk inteiro editado; isso causa upgrades e mudanças de fixture, não pode ser mascarado trocando versões esperadas. Investigar causa e manter compatibilidade com registros de colônia antes de promover. Enfeite TRM1 usa byte superior e não cobre todo carrier; sem certeza de preservação, não promover. A lista de falhas deve permanecer legível, e CI verde de um recorte não autoriza substituir a main inteira.

Adaptações focalizadas de Câmaras/Cidade/cerco e guardas de atlas estão em branches independentes; incorporar somente após prova. O Bastião, troca de piglin, End city/loot e Husk continuam com divergências específicas identificadas na revisão, não alteradas aqui. Nenhum teste Acer nem visual foi aprovado por David para estas mudanças novas.
