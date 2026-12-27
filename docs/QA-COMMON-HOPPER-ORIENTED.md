# Funil lateral — QA isolado de mundo comum

O adaptador é opt-in (`qa-common-hopper-oriented-app`), não habilitado
automáticamente pela main. A direção horizontal é a oposta à face
clicada; faces verticais usam o estado 179 (legado). Ao colocar um
estado lateral, a célula ganha o dono nativo de cinco slots; não há
conversão silenciosa de um nó previamente existente. As cenas privadas
de composteira e shulker conservam seu adaptador anterior.

- `HPC1` preserva os quatro estados laterais, os slots e o cooldown;
  blocos órfãos/arquivos adulterados não são aceitos.
- Na fase de tick comum, o funil empurra pelo bico e puxa apenas de
  cima. Pares nativos são descobertos na mesma fase antes das
  transferências. O relógio cinético antigo não toca o dono nativo.
- O bloqueio elétrico, a UI de cinco espaços, a notificação da leitura
  analógica e a quebra seguem o dono nativo, sem criar uma segunda
  pilha de itens.
- O modelo é resolvido a partir dos recursos locais do jogador, por
  estado. A geometria procedural de fallback é aproximada; o teste
  sem recursos locais não valida a aparência no Acer.
- A validação atual usa baú legado como recipiente, e o próximo passo
  é integrar os estados nativos de baú orientado e duplo (inclusive
  criação preguiçosa do estado). Coleta de entidades caídas, demais
  recipientes e divulgação de pacote não fazem parte desta etapa.

Referências: [Mojang — Hopper](https://www.minecraft.net/en-us/article/hopper),
[Yarn 1.21.1 HopperBlockEntity](https://maven.fabricmc.net/docs/yarn-1.21.1+build.3/net/minecraft/block/entity/HopperBlockEntity.html).
Nenhum recurso de terceiros é incluído.
