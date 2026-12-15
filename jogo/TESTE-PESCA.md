# Pesca do jogo-base: primeira prévia jogável

Abra **QA pesca na margem** em Jogar (Sobrevivência). A cena já tem uma vara equipada
e a câmera voltada para a água. Clique direito uma vez, espere a
boia mergulhar e clique direito novamente para recolher. Não precisa
digitar seed nem copiar seus saves. Veja se esperar a mordida rende
um item, e se recolher cedo não rende nada.

A receita na bancada usa três gravetos na diagonal e duas linhas
abaixo do graveto superior. O bacalhau cru pode ser assado na fornalha ou na fogueira. Em
Sobrevivência, uma captura gasta um uso da vara e dá um ponto de XP;
com inventário cheio, o item cai no chão. Não há sessão persistida no
save. A troca de mundo ou dimensão, perda da vara, água ou chunk, ou
distância superior a 32 blocos, cancela o lance.

Implementação própria, baseada no fluxo descrito no [artigo oficial
Fishing Rod](https://www.minecraft.net/pt-br/article/fishing-rod).
Arremesso → boia → espera de 5 a 30 s → janela de 1 s para recolher.
Ainda sem Isca, Sorte do Mar, efeito de chuva, entidades
enganchadas, variedade completa de peixes ou importação
da tabela Java de pesca. Fallback próprio: bacalhau, couro ou livro
com Durabilidade; tesouro apenas em água aberta, por uma regra
conservadora de 5×5×2. Não são proporções medidas da Java Edition.

A boia e a linha são formas originais. Os ícones originais são o
fallback quando não há arquivo local do jogador. Os IDs 605 a 607
já eram reservados na prévia isolada #31 e foram preservados nesta integração. Não use saves originais
na prévia nem faça downgrade de uma cena que contém os itens novos.

Núcleo de 20 Hz, estado 48 B, sem heap por tick. A boia usa dois
cubos de 36 vértices cada e a linha usa 12 vértices, só enquanto
há um lance, com capacidade reservada junto das outras entidades.
Os três sprites acrescentam 49.152 B em RGBA no nível base do atlas
da mão (até 65.532 B se toda a cadeia de mipmaps estiver residente).
O teste da cena executa o arremesso, detecta a mordida,
recolhe uma única vez e verifica o inventário; a tela e o custo
em FPS do Acer ainda não foram medidos.

```sh
cargo test --locked --release --test dot_pesca --test dot_pesca_itens
cargo run --locked --release --example dot_qa_pesca -- /tmp/techcraft-qa-pesca-nova
```
