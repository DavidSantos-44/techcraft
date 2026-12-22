# Farol: candidato de paridade (não homologado Java)

A bancada usa Rust próprio, sem copiar código ou assets. Ativação isolada por
`experimental-beacon-parity`. O jogo padrão sem a feature continua usando o
estado e o comportamento anterior. Nenhum mapa pessoal deve ser usado.

## Evidência primária disponível

- [Yarn 1.21.1 BeaconBlockEntity](https://maven.fabricmc.net/docs/yarn-1.21.1%2Bbuild.3/net/minecraft/block/entity/BeaconBlockEntity.html):
  efeitos por nível, campos separados de primário/secundário e aplicação ao jogador.
- [Yarn 1.21.1 BeaconScreenHandler](https://maven.fabricmc.net/docs/yarn-1.21.1%2Bbuild.1/net/minecraft/screen/BeaconScreenHandler.html):
  transação `setEffects`, slot de pagamento e validação.
- [Mojang 20w07a](https://www.minecraft.net/en-us/article/minecraft-snapshot-20w07a):
  blocos e lingotes de netherite foram incluídos. O registro TechCraft desta base
  ainda não os oferece; esta fatia não reivindica essa cobertura.
- [Mojang 23w32a](https://www.minecraft.net/en-us/article/minecraft-snapshot-23w32a):
  NBT `primary_effect` e `secondary_effect` separados; `active_effects` no jogador.
- [Mojang 1.20.3](https://www.minecraft.net/en-us/article/minecraft-java-edition-1-20-3):
  comandos `tick query`, `tick freeze`, `tick step` para depuração.

Os documentos não dão a fórmula completa nem os tempos de todas as bordas.
A instalação Java 1.21.1 local não estava conectada; nenhum desses resultados
é apresentado como comparação medida com a instalação.

## Hipóteses candidatas, confrontar na instalação original descartável

1. Pirâmides completas de 1, 2, 3 e 4 camadas: primários velocidade/pressa;
   resistência/salto; força. Regeneração é secundário, disponível apenas no
   nível 4. Pagamento empresta nenhum item: confirmar custa exatamente um,
   inclusive no criativo; cancelar não deve consumir. No nível 4, escolha
   primário sem secundário (I), secundário igual (II) ou regeneração (I+I).
2. Conferir `/data get block x y z` após cada confirmação (primário e secundário)
   e tocar no efeito enquanto o jogador está na área de influência. Duração
   esperada neste candidato: 220/260/300/340 ticks, renovação a cada 80 ticks.
   Medir com `/time query gametime` e `/data get entity @s active_effects`;
   a renderização dos segundos arredonda. `/tick freeze` mantém jogadores
   ativos, então não inferir a fase só por congelar o mundo.
3. Remover a borda de cada camada inferior após configurar força/II ou
   regeneração. O candidato retém o primário a qualquer nível positivo e
   desliga o secundário abaixo de 4; comparar antes de afirmar paridade.
   Desligar toda a base deve deixar efeito já aplicado acabar normalmente.
4. Em posições no limite horizontal da caixa e abaixo dela, verificar se
   a caixa do corpo intercepta o alcance 20/30/40/50; acima, conferir até
   o teto do mundo. A hipótese é caixa do bloco expandida, não esfera.
   Vidro e bedrock acima devem deixar passar, pedra deve interromper.
5. Guardar o mundo e reabrir, repetir sem pagar. Comparar a escolha exata
   com o NBT. O envelope QA v83 guarda somente seleção explícita adicional,
   valida dimensão/coordenada/efeito e integra o v15/v63 interno sem modificar
   os bytes desse núcleo. A fase global de renovação após reabrir ainda
   não foi calibrada contra Java.

A UI deste candidato ainda transporta a transação por escolha cíclica de QA;
não é a GUI original. Cor do feixe por vidro, Netherite e apresentação de
partículas não fazem parte desta fatia.
