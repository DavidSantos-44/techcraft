# Baú do End (jogador offline)

Um único estoque com 27 slots no jogador: todos os baús do End de todas
as dimensões acessam esse estoque. Baús comuns não têm acesso. Adjacência
não os junta; tampa bloqueada impede abrir. Normal, clique secundário,
Shift-clique e Q seguem o inventário existente sem sinal de comparador.
Mudar de dimensão fecha a tela. Morte, quebra ou troca de bloco não
derrubam o conteúdo.

Receita: oito obsidianas em volta de um olho do End. Quatro direções,
luz 7, resistente a explosões e não movido pelo pistão. Com picareta
e sem Toque Suave, quebra em oito obsidianas; com Toque Suave, devolve
o baú. A textura do corpo usa a folha local de baú do End sem distribuí-la;
a reserva sem instalação é procedural. Sem animação da tampa nesta etapa.

ENC1/v34 é opcional e global ao jogador; 27 slots na representação
existente (inclui durabilidade, nome e encantamentos). Sem conteúdo
o formato anterior não muda; truncamento e slots inválidos não abrem.
Esta etapa remove a pendência do bloco correspondente dos moldes
locais do End. Não gera cidades automaticamente e não altera o saque
dos baús do navio.

Teste: `cargo test --locked --features render,audio --lib ender_chest`.
