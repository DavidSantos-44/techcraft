# Prévia integrada do jogo-base

Extraia em pasta nova e abra `Iniciar-teste-do-jogo-base.cmd`. O
atualizador e o mundo original ficam fora da prévia. Não importe seus
saves. Não é preciso repetir tudo que já tiver sido aprovado na tela.

### Primeiro: água, vila e árvores

1. **QA rio encosta 1** e **2**: confira se o rio desce os degraus sem
   trecho seco no meio. Em **QA Corrente empurra**, solte o teclado na
   água e compare com **QA Água colocada**.
2. **QA Recuo interior** deve secar ao abrir; **QA Agua alimentada**
   deve manter a corrente. Em **QA Obsidiana na caverna**, a água deve
   ficar acima da obsidiana, visível pelo vidro.
3. **QA vila e apoios**: olhe lanternas, postes, poço e telhado. Procure
   uma fresta real entre dois blocos que deveriam encostar ou um bloco
   apoiado em nada. As casas de profissão continuam no teste.
4. **QA Pinheiro alto**, **QA Selva gigante** e **QA Floresta escura**:
   compare altura e fuste, troncos 2×2 nas duas últimas e a cobertura
   das copas no topo.

### Se quiser testar as mecânicas novas

- **QA Baú duplo**: 54 espaços pela esquerda e direita, mesma ordem.
  Quebrar uma metade não deve soltar ou apagar os itens da outra.
- **QA Repetidor de redstone**: atraso no sinal frontal, trava lateral e
  clique que muda o atraso. A condução através de sólido é outra frente.
- **QA Horta de abóbora**: um corte com tesoura solta quatro sementes,
  terra arada aceita plantio e uma tocha vira lanterna com a esculpida.

As cenas isolam regressões distintas. Se alguma falhar, o nome da cena
e o que aconteceu bastam. O visual e o preset não foram reduzidos.
