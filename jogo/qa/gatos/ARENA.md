# Arena descartável do gato

A arena só existe num executável compilado com `qa-cat-arena`. Não entra
na geração normal, no pacote geral nem no atualizador.

1. Rode `cargo run --locked --features qa-cat-arena --example dot_qa_gato_arena -- <pasta-nova>`.
   O preparador recusa uma pasta existente e cria apenas `mundos/qa-gato`.
2. No executável QA (`render,audio,qa-cat-arena`), use essa pasta como
   diretório de trabalho, também em `TECHCRAFT_QA_CAT_ROOT` (caminho absoluto).
   Para teste em tela use `TECHCRAFT_JAVA_REF` com o arquivo da instalação
   local; não copie o JAR para o pacote. Desligue o atualizador com
   `TECHCRAFT_UPDATE_URL=off`.
3. Abra **QA Gato**. A primeira tentativa foi roteirizada para este
   cenário: use o peixe olhando para o gato, confira que um peixe saiu da
   pilha e que ele sentou. Selecione um espaço vazio e clique para levantar.
4. Use **Salvar e sair**, reabra e confira a pose. O marcador enterrado guarda
   o estado somente nesse save; não é um formato de entidade para mundos comuns.

A textura só recebe uma camada se houver espaço depois das reservas
existentes. A validação de código usa textura sintética. Isso não comprova
fidelidade em tela, domesticação aleatória em jogo normal, ou spawn em vilas.
