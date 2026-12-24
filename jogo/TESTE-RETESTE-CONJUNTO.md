# TechCraft: salvar e sair + espada
No Windows, extraia em pasta nova separada do jogo e abra
`Iniciar-teste-salvar-espada.cmd`. O atualizador fica desligado.
Não use nem copie seus mundos reais para essa pasta.

1. **QA salvar itens e XP no chão.** Deixe os itens no chão e permaneça
   alguns segundos na plataforma para o terreno ao redor carregar.
   Aperte Esc → **Salvar e sair**. O menu deve voltar. Reabra o mundo
   e alcance os itens e orbes, sem precisar repetir o teste da vaca.
2. **QA espada na praca.** Sem mover a câmera, confira a lâmina alta
   em diagonal e o cabo na mão. Depois dê um golpe parado e outro
   ao pousar de um pulo: a espada deve acompanhar a mão.

O erro de gravação vinha da grama alta destruída pela água: quando
a planta não soltava semente, ainda nascia uma pilha com zero itens.
A correção impede a criação dessa pilha, sem descartar itens válidos.
