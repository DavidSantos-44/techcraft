# QA Travessia do End

Cenário descartável em **Sobrevivência**. Ele começa após o dragão,
na saída externa que a pérola realmente usa. Não é teleporte para
a cabine e o preparador não altera o gerador de mundos comuns.

O preparador `dot_qa_travessia_end` (feature `qa-end-native`) recebe o
JAR da instalação local e a pasta isolada `qa-end-nativo`, com
`mundos` já criada. Só cria o cenário se encontrar um caminho a
pé na seed 6. Se o save existir, preserva seus bytes e não exige
o JAR novamente para validar a bancada existente. Nenhum asset
original deve ser incluído no pacote. A automação Windows usa
apenas um catálogo sintético do próprio repositório.

## Roteiro da próxima prévia geral

1. Escolha **QA Travessia do End** no menu. O ponto inicial é
   **X −45, Y 100, Z 166** (F3). O portal externo está na ilha.
2. Vá a pé na direção **X −40, Z 155**, até a entrada; explore a
   cidade e o navio. Sem F7. O traçado interno varia com o catálogo.
3. Retire o élitro da moldura. Salve, reabra e verifique que
   a moldura não entrega outro.

A bancada não inicia uma luta com o dragão. A prova automática
de queda da pérola e recompensa persistida é separada e não
substitui o teste visual e de navegação no computador do jogador.
