# QA Recipientes e Bigorna

A sala descartável abre em Sobrevivência, olhando para a fornalha. As quatro
estações ficam na mesma fileira, da esquerda para a direita.

1. **Fornalha e defumador:** aponte para o resultado e pressione Q. Deve cair
   um item e a pilha deve baixar de quatro para três. O XP guardado sai na
   primeira retirada, não se repete ao tirar o restante.
2. **Suporte de poções:** aponte para o açúcar e pressione Ctrl+Q. Os quatro
   açúcares saem juntos. A garrafa e as cargas existentes permanecem.
3. **Bigorna:** coloque a espada do primeiro slot na entrada. Digite
   `Aço do Açude` e recolha o resultado com Shift+clique. O nome deve ficar
   inteiro, com os acentos, e o custo deve ser um nível.
4. **Salvar e reabrir:** confira a espada nomeada, os itens descartados que
   não recolheu e o conteúdo restante das estações.

A sala não requer texturas externas nem ativa a caixa de shulker. Ela não usa
mundos pessoais. Para CI, `dot_qa_estacoes` aceita apenas uma pasta nova; o
teste do App modifica apenas uma cópia do save preparado.
