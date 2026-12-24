# Pérola — adaptador QA de contato residente

Base: Geral25 + cinemática/colisão/dano de queda. Sem App, registro, mudança de save, asset ou alteração do gameplay comum.

O adaptador percorre uma vez o segmento de um tick e limita a busca de alvos pela primeira geometria de bloco, gateway ou fronteira não residente. Mobs vivos residentes e molduras/quadros suportados podem vencer apenas quando mais próximos. Empates seguem a ordem conservadora do motor; nenhuma ação de impacto é executada. Se todos os alvos conhecidos ficam atrás de uma fronteira ausente, o resultado permanece pendente (não teleporte nem dano). Só o caminho livre avança posição e aplica arrasto e gravidade.

As AABBs são do próprio TechCraft, não uma declaração de equivalência do predicado de alvo, margem ou hitbox de Java. Dragão, shulkers, balas, outros carriers, owner/veículos, portais e carregamento fora dos chunks residentes ainda precisam de suas provas. O estado de dano/teleporte é intencionalmente separado da seleção. Nenhuma moldura ou mob é alterado.

O passo posterior deve integrar o relógio de 20 ticks/s e cooldown transitório no App sob raiz QA assinada, persistência de pérolas em voo via schema dedicado (não reinterpretar registros legados) e não mudar as frentes de cidade/portal do End do Muse.
