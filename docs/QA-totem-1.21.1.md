# Totem da Imortalidade — primeira fatia QA sem perfil numérico padrão

O [artigo oficial Taking Inventory: Totem of Undying](https://www.minecraft.net/en-us/article/taking-inventory--totem-undying)
confirma o consumo único no dano fatal com item equipado, remoção dos efeitos,
Regeneração II, Resistência ao Fogo e Absorção II, e exceções do vazio e do
comando kill. A documentação [Yarn LivingEntity 1.21.1](https://maven.fabricmc.net/docs/yarn-1.21.1%2Bbuild.3/net/minecraft/entity/LivingEntity.html)
mostra tryUseTotem(DamageSource), e [DamageTypeTags](https://maven.fabricmc.net/docs/yarn-1.21.1%2Bbuild.3/net/minecraft/registry/tag/DamageTypeTags.html)
expõe a categoria que ignora invulnerabilidade. O [bug confirmado MC-255829](https://bugs.mojang.com/browse/MC-255829)
demonstra que um aldeão que segura o item pode consumi-lo quando seria morto.

Não havia acesso à instalação 1.21.1 local. Os documentos não expõem os três
tempos exatos, a vida em pontos do jogador imediatamente após a ativação,
nem a prioridade entre as duas mãos do jogador na versão alvo. Não inventar
esses números: a feature `experimental-totem` deliberadamente não tem perfil
padrão. Os testes injetam parâmetros sintéticos claramente diferentes de
um perfil vanilla (2,5 pontos e 137/93/61 ticks). Os níveis dos três
efeitos são os confirmados; a Absorção II utiliza a regra de absorção já
existente em TechCraft. Nenhum perfil ou evento transitório entra no save.

A única transação fica no dano central do Survival: verifica dano aplicado
após redução/absorção, seleciona um único item da mão escolhida pelo perfil,
consome, limpa efeitos, restaura e aplica o perfil. Dano não fatal não
consome. Vazio e causa de comando de morte são recusados; não se cria um
comando kill novo. Veneno/fome não dispararam uma ressurreição artificial
nos caminhos que já limitam a vida mínima. Dano de lava em lote deixa de
seguir queimando após a nova resistência. Não há obtenção por raid,
evocador, receita, criativo ou loot importado. Item 779 e um tile adicional
só existem no registro/atlas da feature; a arte e o rótulo local são
lidos em runtime, sem arquivo de terceiros embutido. Sem arte local o
tile QA fica transparente, não se inventa outro desenho.

Persistência: nesta fatia não há v86. Escritores recusam ItemId 779 ainda
presente em slots/portadores legados antes de substituir o arquivo, sem
limpar o inventário e sem permitir perda silenciosa. Depois de consumir
o totem, saúde, absorção e os efeitos usam os codecs existentes e devem
reabrir sem reativar a transação. Não distribuir mundos com o item ainda
equipado até a futura proteção de formato.

## Referência legítima pendente (mundo Java descartável)

- Confirmar HP, duração restante em ticks e nível dos efeitos logo após
  dano letal com totem em cada mão, com as duas mãos preenchidas, e após
  dano não fatal. Guardar o resultado local de `/data get entity @s Health`,
  `AbsorptionAmount` e `active_effects` junto do tempo de simulação para
  distinguir o decaimento do primeiro tick. Não usar mundo pessoal.
- Repetir dano letal com item somente na mochila, vazio e kill (sem
  alterar configuração global). Verificar saúde/consumo/contagem.
- Só depois desses resultados instalar um perfil numérico real e testar
  a animação/som local originais. Nenhuma animação ou som falso nesta
  fatia. Não afirmar aprovação visual.
