# Muda/árvore na fronteira Pending (somente QA)

A via de random tick natural anterior permite árvore crescer atravessando
um chunk ausente; commit_tree pode criar Chunk::new editado antes da
chegada do terreno. A ferramenta de fertilizar já fazia a validação
de residência. O App com lane regional certificada no Overworld usa
a mesma precondição antes de uma árvore natural; se uma célula do
shape estiver ausente, não escreve nada. A muda permanece intacta.
Não altera RNG, distribuição, forma de árvore, código de geração
comum, física de fluidos ou random tick padrão (resident_only=false).
Não acelera retry, nova tentativa natural posterior pode crescer.

Provas determinísticas com RNG fixture seed146116, posição x15/y81/z8,
shape de carvalho cruzando o chunk vizinho:
- Core: tentativa de crescimento válida cria árvore no legado, na
  variante residente nada muda enquanto falta vizinho; após Ready,
  a mesma tentativa produz 57 alterações com IDs e canais de luz
  exatamente iguais ao legado.
- App: helper usado pelo update e planner/lane reais; geometria
  sintética de transporte, não certificação de terreno. Pending
  recebido, conserva sapling e chunk residente/edited, chega Ready
  por publicação, mesma chance do RNG produz árvore integral.
  Controle legado intocado.

QA exclusivamente. Não cobre todos sistemas que podem editar chunk
ausente e não ativa nascentes em mundo comum.
