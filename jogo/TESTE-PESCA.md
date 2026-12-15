# Protótipo headless: pesca do jogo-base

Fonte de comportamento: [Fishing Rod, artigo oficial Minecraft](https://www.minecraft.net/pt-br/article/fishing-rod). Implementação própria; não inclui código, imagens, sons nem arquivos de dados de terceiros.

```sh
cargo test --locked --offline --test dot_pesca -- --nocapture
```

Núcleo de 20 Hz: Idle → arremesso balístico → boia na água → espera de 5–30 s → mordida com janela inicial de 20 ticks. Recolher cedo ou depois da janela não premia. Perder a mordida agenda outra espera sem arremessar de novo. Alcance inicial de 32 blocos, cancelamento por troca de vara, distância, troca de mundo/dimensão, perda da água e chunk ausente. A água rasa ainda permite peixe/lixo; tesouro requer volume aberto 5×5×2 de água e duas camadas livres acima, confirmado na recolha. As taxas 10/5/85 e essa forma conservadora são do protótipo, não medições Java. Sem mãos/entidades enganchadas, chuva, encantamentos, XP, durabilidade, tipos individuais ou reação visível por enquanto. A posição da boia é o centro da célula; a casca precisa ajustar Y pela superfície visual do motor. Não persistir a sessão: ao recarregar, inicializar inativa.

## Integração mínima sem alterar saves antigos

1. Reservar IDs livres de ItemRegistry em coordenação com o PR #23. A série até 599 tem constantes/uso, 500–583 pertence às poções, IDs 600/601 estão em evolução nas árvores. Não reutilizar IDs: slots gravam u16 + quantidade/durabilidade e não têm nomes estáveis no save. Conferir resolução de nome/alias em `vanilla_data.rs`, atlas/variante de vara como recursos opcionais do jogador e uso/stack 1 antes de publicar. Leitores anteriores não foram validados para novos itens; não prometer downgrade.
2. Receita: graveto no canto superior direito; graveto no centro e linha à direita na segunda fila; graveto no canto inferior esquerdo e linha no canto inferior direito. Usar IDs existentes ITEM_STICK/ITEM_STRING e nova vara confirmada; fonte empírica citada acima. A importação atual de receitas só resolve resultado conhecido.
3. Em `App::use_right`, consumir só o clique inicial da vara antes das regras de colocação/repetição, com `cast` a partir do olho ou `reel` se já ativa. Ao abrir/trocar/fechar mundo, incrementar epoch mesmo com seed idêntica e cancelar sessão; liberar o estado quando a seleção muda. `App::update(dt)` com acumulador limitado; sem progredir pausado. `Tick::Bite` orienta animação/som; recompensa só no `Reel::Caught`. Desenhar uma boia/linha procedural leve dentro do pipeline atual, sem polling no HUD.
4. O leitor local de loot (`vanilla_data.rs`, filtro de DataKind::Loot) ainda ignora `gameplay/fishing`; `LootBake` tem mapas só de blocos/mobs/baús. Para integração posterior, admitir apenas as quatro tabelas necessárias e resolver sub-tabelas/condições de água, enchants e sorte em slot separado, com fixture sintética e fallback explícito. Não executar a tabela principal sobre uma categoria já sorteada (evitar dupla ponderação). Se as tabelas falharem, o enum atual é entrada para uma tabela própria, não uma recompensa de inventário já pronta.

Trabalho no pior caso: arremesso consulta até oito pontos por tick; boia estável consulta duas células por tick; o teste de tesouro lê até 100 células uma vez na recolha. Nenhuma leitura cria chunks. Sem alocação por tick, alterações no mundo, IO, GPU ou custo quando não registrado no App. Custo no Acer ainda não medido.
