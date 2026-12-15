# Voltar do End: teste de cama e ponto inicial

Os três mundos são descartáveis, em Sobrevivência. O dragão já foi
contado como derrotado, com ovo e portal abertos. Não precisa lutar
novamente. Começa na borda da saída, olhando para dentro.

1. **QA retorno cama removida:** pressione **W** um pouco e aguarde a
   troca de dimensão. Deve chegar ao ponto inicial do mundo principal,
   não ao lugar da cama removida.
2. **QA retorno cama valida:** repita. Deve chegar à cama registrada.
3. **QA retorno cama bloqueada:** repita. Cama ainda existe, mas
   não há espaço para o jogador; deve chegar ao ponto inicial.

Nas três cenas, devem continuar **7 lingotes de ferro** na segunda
vaga e a mesma barra de vida e XP. Na cena de cama válida, pode salvar,
sair e reabrir para conferir que posição e inventário continuam.
Nada deve ser testado usando seu save principal.

O teste automatizado usa o portal da fortaleza gerada, caminha em
ambas as lâminas e salva/reabre pela interface do App. O combate não
é repetido; o próprio handler de derrota cria o estado inicial
controlado de ovo, XP e saída. Reentrar no End nesse teste mantém
o dragão derrotado, o ovo e os orbes sem criar recompensas novas.
Não inclui créditos, geração de gateway ou renascer o chefe.

Para criar os mundos de bancada numa pasta **nova**, pela bancada de
testes com render habilitado:

    TECHCRAFT_QA_RETORNO_END=/tmp/qa-retorno-end-novo cargo test --features render --lib gera_qa_retorno_end -- --ignored --nocapture

Referência de comportamento: portal de volta descrito em
[Ender Dragon (Minecraft)](https://www.minecraft.net/en-us/article/ender-dragon).
No JAR oficial Java 1.21.1, o caminho de retorno do jogador chama a
busca de destino de renascimento do jogador; é inspeção do contrato,
não teste jogado no Java.
