# Movimento do jogador na fronteira Pending (somente QA)

O World comum lê chunk ausente como AIR. Uma sessão regional que
mantém chunks Pending não pode permitir que o jogador caia pela
ausência de terreno. Esta opção QA só é usada no App Overworld com
lane regional instalada, nunca na física comum.

Antes do deslocamento horizontal, verifica as colunas de chunks
tocadas pela união da AABB inicial e deslocada (inclusive lacuna
que seria saltada por impulso). Se alguma estiver ausente, não
resolve aquele eixo nesta atualização e zera sua velocidade, sem
colidir com bloco fictício nem ajustar posição retroativamente.
Eixo tangencial e movimento vertical continuam normalmente na
coluna residente. Se a pose inicial cobre chunk ausente, suspende
o update da física do jogador sem mudar pose/velocidade/on_ground,
até a chegada Ready. Não inventa suporte nem teleporta o jogador.
O wrapper comum e a queda com perfil de efeito continuam com a
política normal. A varredura extrema é limitada a 64 chunks por
eixo.

Provas:
- Core: controle normal ainda atravessa, QA segura caminhada; mantém
  deslizamento diagonal, subida voando, gravidade/suporte reais,
  rejeita impulso que saltaria uma lacuna, suspende pose ausente
  e retoma dez passos exatamente iguais ao controle após Ready.
- App: helper de movimento usado no update e lane/streamer reais em
  geometria sintética descartável; dez passos na fronteira Pending,
  ausência não cria chunk, publicação/chegada Ready e dez passos
  subsequentes iguais à física comum.
- Veículos montados, teleporte direto, timers de sobrevivência e
  outros pontos que não passam pela física do jogador ainda exigem
  auditoria. Não é abertura de movimento normal nem solução geral
  de streaming. Nenhum piso/mesh/collision shape novo.
