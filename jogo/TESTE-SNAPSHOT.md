# Comparação da captura de seções

Use uma pasta nova. Os dois atalhos abrem a mesma cena, com o atualizador desligado:

- `Iniciar-comparacao-A.cmd`: captura anterior.
- `Iniciar-comparacao-B.cmd`: captura otimizada.

1. Abra um dos atalhos e entre em **QA encosta e fluxo**. Use o mesmo preset Bonito nos dois. Mire no bloco dourado, coloque o balde de água em cima dele e acompanhe a descida com F3 aberto.
2. Feche o jogo e repita com o outro atalho. Compare o desenho da água, o FPS e o STR no mesmo trecho. Cada pasta conserva seu próprio mundo: não copie o save de um lado para o outro.
3. Quando a janela do launcher juntar 240 capturas, ela imprime P50, P95 e pior tempo da captura de seções em CPU e guarda a linha em `medicao-snapshot.txt` na pasta daquele teste. Esse número não é o tempo total do frame. O mesmo arquivo registra o tempo total em lotes de 600 quadros jogados, incluindo quantos ficaram acima de 5,56 ms. Não há envio automático.

A única diferença entre os atalhos é como o jogo obtém os blocos e a luz dos chunks vizinhos. Mecânica, preset e malha esperada são iguais.
