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

## Sessão transitória candidata (sem layout ativo)

O [BeaconScreen Java 1.21.1](https://maven.fabricmc.net/docs/yarn-1.21.1%2Bbuild.3/net/minecraft/client/gui/screen/ingame/BeaconScreen.html)
descreve os widgets de escolha primária/secundária, nível II e confirmar/cancelar.
A [PaymentSlot](https://maven.fabricmc.net/docs/yarn-1.21.1%2Bbuild.1/net/minecraft/screen/BeaconScreenHandler.PaymentSlot.html)
é separada do inventário comum. Os métodos públicos não mostram as coordenadas.
A instalação local continua indisponível; não desenhamos uma substituição
arbitrária nem incorporamos a arte. A sessão e o adaptador App ficam
inativos até a futura integração com layout medido.

A sessão tem um único item de pagamento real, seleção provisória, validação
da dimensão/posição/bloco/nível atual na confirmação e custo de um item.
Shift devolve ao inventário se houver espaço, sem consumir ou duplicar.
Fechar/cancelar restitui o pagamento; com inventário cheio o App deixa uma
única pilha recuperável. Q e Ctrl+Q retiram no máximo um (capacidade do slot)
e não atuam com cursor ocupado. A confirmação fecha a sessão, sem cobrar
duas vezes; o v83 não muda. A sessão é descartável e precisa ser fechada
na troca de mundo/dimensão/abertura de outra tela e quando o bloco for
removido; a futura UI deve ligar esses pontos, não manter um rascunho
vivo entre a substituição e a re-colocação de um farol.

Ainda conferir na instalação Java a seleção de secundário antes do primário,
a troca de primário depois de escolher o nível II e os gestos completos da
interface. Os testes atuais comprovam conservação de itens e consistência
interna, não equivalência visual nem todas as bordas da interface.

## Sobreposição de efeitos (experimento separado)

A API documentada de Yarn 1.21.1, [StatusEffectInstance.hiddenEffect](https://maven.fabricmc.net/docs/yarn-1.21.1%2Bbuild.3/net/minecraft/entity/effect/StatusEffectInstance.html#hiddenEffect), descreve que um efeito mais fraco encoberto continua perdendo duração e retorna quando o efeito mais forte, de menor duração, termina. O EffectSet atual descarta esse efeito. A fatia QA demonstra o problema com farol de nível 4, Velocidade II e a duração de uma poção Velocidade I do cadastro TechCraft, nas duas ordens de aplicação.

experimental-beacon-overlap implementa a fronteira de duração/força em ticks inteiros, finitos, para as seis famílias de efeito do farol. A prova exercita 2.058 ordens/combinações discretas contra oráculo independente e a rotina real de pulsos de Regeneração. O adaptador App usa a mesma seleção, pagamento, verificação de distância e emissão de pulsos de farol que o candidato anterior. Duração e amplificador da poção são os do cadastro do projeto; não constituem medição do cliente Java. Após sair do alcance, a camada inferior reaparece com o tempo já transcorrido; não há cura de ambas as camadas em paralelo.

É um adaptador explicitamente usado só pelo teste App: não altera a aplicação normal de poções, o relógio de Survival, os mobs, o save v83 ou o jogo padrão. A integração futura deve centralizar todos os produtores e clear/remove, e persistir a fila oculta por entidade de forma limitada, com coordenação de formato. Não serializar uma prova parcialmente restaurável: enquanto esse estado não estiver integrado ao codec, não há cena jogável nem alegação de fidelidade total. Efeitos infinitos, visibilidade/ambient/partículas e validação de fase em instalação Java original continuam de fora.

## V92: integração candidata de efeito oculto do jogador

O estado experimental usa Option<Box<HiddenEffects>> em SurvivalState, criado somente quando duas durações concorrentes realmente se encobrem. Mob e EffectSet continuam sem fila oculta. Poção de beber/respingo, farol e regeneração da maçã dourada passam pela aplicação central do jogador; as outras famílias mantêm a rotina antiga. O relógio de uma fila segue ticks inteiros e fase sub-tick fracionária, sem alocação em jogadores sem efeito oculto. Em passo longo, a promoção acontece na expiração exata, sem emitir pulsos de camadas ocultas. Quando só resta a camada visível, a fila desaparece e a rotina antiga continua com os segundos/fase projetados.

O [changelog oficial Java 1.20.2](https://www.minecraft.net/en-us/article/minecraft-java-edition-1-20-2) descreve active_effects e hidden_effect recursivo para entidades/jogadores; o formato DVXL não copia NBT. V92 (HEF1/HEF2) é um rodapé condicional de estado do jogador, com tipos em ordem canônica, duração e fase, camadas em força decrescente e duração crescente. Rejeita duplicatas, camadas dominadas, fases inválidas, divergência da projeção ativa, corrupção e versão interna não reconhecida; sem fila oculta, nenhuma versão nova, bytes anteriores preservados. V83 continua legível por dentro. Não há ativação default nem migração de saves comuns.

Leite elimina as duas camadas através da rotina real clear_effects, como descrito pela Mojang em [Trial Chamber prepping](https://www.minecraft.net/en-us/article/trial-chamber-prepping). Respawn preserva o reset já existente do projeto, sem nova regra de morte. A auditoria de fase em instalação Java original permanece necessária; o [changelog 1.20.3](https://www.minecraft.net/en-us/article/minecraft-java-edition-1-20-3) documenta 20 ticks/s normal, não a integração de frames TechCraft. Legacy Regeneration de período em segundos não é convertido sem referência; efeitos infinitos, metadados de ícones/ambient/partículas e filas de mobs ficam fora da primeira fatia.
