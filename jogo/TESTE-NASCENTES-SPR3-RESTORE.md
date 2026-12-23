# Recuperação independente de SPR3 (somente QA)

O formato SPR3 existente conserva época e revisão persistida 1,
contendo SPR2 e SPR1/DVXL com os checksums existentes. A recuperação
não precisa do objeto Produced, do worker anterior ou da sua chave de
transporte. Recebe bytes de um save descartável; não acrescenta versão
ao save comum nem um caminho de menu.

- Limite de entrada 34 MiB (os envelopes internos mantêm seus limites
  próprios), validações de identidade, receita, época/revisão, tag e
  checksums antes de iniciar prova. Checksum verifica integridade,
  não autenticação contra alguém que reescreva o arquivo e o digest.
- Um worker compartilhando a licença global com o produtor e fila de
  um resultado. Validação dos bytes e toda recomputação fora do frame.
  Recompõe o piloto inicial e prova dez chegadas reais no vizinho
  certificado, exige descriptor idêntico, só então devolve World
  decodificado e snapshot Ready imutável.
- Cancelamento sem join no frame. Uma preparação inicial indivisível
  ainda pode estar em execução; o worker verifica a flag antes/depois
  das etapas e a prova de expansão tem checkpoints cooperativos.
  Nunca entrega resultado cancelado. Não há promessa de latência
  absoluta. Busy não dispara segundo worker.
- A lane restaurada começa na revisão persistida 1 e numa nova época
  de transporte. Rejeita revisão antiga e identidade estrangeira.
  Ready não substitui chunk residente/editado, Pending desconhecido
  não gera fallback.

Teste: origem de SPR3 gerada pelo produtor real, descarte de Produced;
oito negativas antes da prova, descriptor falso com digest válido
reprovado após prova, cancelamento/busy, duas reaberturas independentes
a partir dos bytes, 50 chunks por reabertura (residentes prevalecem),
2 Pending desconhecidos, publicação stale ignorada, duas fontes
retiradas, duas edições preservadas e bytes anteriores intactos.
A prova é cara (~23–25 s por recuperação), inadequada para streaming
comum. O fixture não testa I/O de arquivo do menu, GPU ou FPS do Acer.
