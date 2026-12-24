# QA: 81 itens adicionais na ejeção ordinária do dispensador

Base: Minecraft Java 1.21.1, manifesto oficial Mojang e cliente/mapeamentos
verificados por SHA-1 (cliente `30c73b1c5da787909b2f73340419fdf13b9def88`;
mapeamentos `2244b6f072256667bcd9a73df124d6c58de77992`). Consulta em memória;
nenhum arquivo, asset, bytecode ou trecho Mojang é distribuído.

Critério: campo do item/registro correspondente sem comportamento especial na
inicialização de Dispenser/DispenseItemBehavior, sem implementação de
ProjectileItem e sem registro pelo construtor ou cadeia de superclasses.
Foram checadas também referências a Blocks: a abóbora esculpida, a caixa
shulker e TNT entram por esse caminho. O escudo registra no construtor.
Esses casos não pertencem ao conjunto genérico. O catálogo anterior de
171 IDs permanece intacto.

Pareamentos adicionais (nome/ID Java -> ID local):
- `BARREL` -> `ITEM_BARREL`
- `BEEHIVE` -> `ITEM_BEEHIVE`
- `BEETROOT_SEEDS` -> `ITEM_BEETROOT_SEEDS`
- `BEETROOT_SOUP` -> `ITEM_BEETROOT_SOUP`
- `BEE_NEST` -> `ITEM_BEE_NEST`
- `BOOK` -> `ITEM_BOOK`
- `BOW` -> `ITEM_BOW`
- `BROWN_MUSHROOM` -> `ITEM_BROWN_MUSHROOM`
- `CAKE` -> `ITEM_CAKE`
- `CARROT` -> `ITEM_CARROT`
- `CARROT_ON_A_STICK` -> `ITEM_CARROT_ON_A_STICK`
- `CHORUS_FLOWER` -> `ITEM_CHORUS_FLOWER`
- `CHORUS_FRUIT` -> `ITEM_CHORUS_FRUIT`
- `CHORUS_PLANT` -> `ITEM_CHORUS_STEM`
- `COCOA_BEANS` -> `crate::dye_palette::COCOA_BEANS_ITEM`
- `COMPARATOR` -> `ITEM_COMPARATOR`
- `COMPASS` -> `ITEM_COMPASS`
- `COOKIE` -> `ITEM_COOKIE`
- `CRIMSON_FUNGUS` -> `ITEM_INFERNAL_FUNGUS`
- `DEAD_BUSH` -> `ITEM_DEAD_BUSH`
- `DIAMOND_AXE` -> `ITEM_DIAMOND_AXE`
- `DIAMOND_HOE` -> `ITEM_DIAMOND_HOE`
- `DIAMOND_PICKAXE` -> `ITEM_DIAMOND_PICKAXE`
- `DIAMOND_SHOVEL` -> `ITEM_DIAMOND_SHOVEL`
- `DIAMOND_SWORD` -> `ITEM_DIAMOND_SWORD`
- `DIRT_PATH` -> `ITEM_DIRT_PATH`
- `DRAGON_BREATH` -> `ITEM_DRAGON_BREATH`
- `DRAGON_EGG` -> `ITEM_DRAGON_EGG`
- `ENCHANTED_BOOK` -> `ITEM_ENCHANTED_BOOK`
- `ENDER_EYE` -> `ITEM_EYE_OF_ENDER`
- `ENDER_PEARL` -> `ITEM_ENDER_PEARL`
- `END_CRYSTAL` -> `ITEM_END_CRYSTAL`
- `END_PORTAL_FRAME` -> `ITEM_FINAL_FRAME`
- `FISHING_ROD` -> `ITEM_FISHING_ROD`
- `GLOW_INK_SAC` -> `ITEM_GLOW_INK_SAC`
- `GLOW_ITEM_FRAME` -> `ITEM_GLOW_ITEM_FRAME`
- `HONEY_BOTTLE` -> `ITEM_HONEY_BOTTLE`
- `INK_SAC` -> `ITEM_INK_SAC`
- `IRON_AXE` -> `ITEM_IRON_AXE`
- `IRON_HOE` -> `ITEM_IRON_HOE`
- `IRON_PICKAXE` -> `ITEM_IRON_PICKAXE`
- `IRON_SHOVEL` -> `ITEM_IRON_SHOVEL`
- `IRON_SWORD` -> `ITEM_IRON_SWORD`
- `ITEM_FRAME` -> `ITEM_ITEM_FRAME`
- `JACK_O_LANTERN` -> `ITEM_JACK_O_LANTERN`
- `MELON` -> `ITEM_MELON_BLOCK`
- `MELON_SEEDS` -> `ITEM_MELON_SEEDS`
- `MILK_BUCKET` -> `ITEM_MILK_BUCKET`
- `MUSHROOM_STEW` -> `ITEM_MUSHROOM_STEW`
- `NETHER_BRICKS` -> `ITEM_INFERNAL_BRICKS`
- `NETHER_WART` -> `ITEM_NETHER_WART`
- `NETHER_WART_BLOCK` -> `ITEM_CRIMSON_LEAVES`
- `OAK_DOOR` -> `ITEM_WOODEN_DOOR`
- `OAK_HANGING_SIGN` -> `ITEM_OAK_HANGING_SIGN`
- `OAK_SIGN` -> `ITEM_OAK_SIGN`
- `PAINTING` -> `ITEM_PAINTING`
- `POISONOUS_POTATO` -> `ITEM_POISONOUS_POTATO`
- `POPPY` -> `ITEM_FLOWER`
- `POTATO` -> `ITEM_POTATO`
- `PUMPKIN` -> `ITEM_PUMPKIN`
- `PUMPKIN_PIE` -> `ITEM_PUMPKIN_PIE`
- `PUMPKIN_SEEDS` -> `ITEM_PUMPKIN_SEEDS`
- `RABBIT_STEW` -> `ITEM_RABBIT_STEW`
- `REDSTONE_TORCH` -> `ITEM_REDSTONE_TORCH`
- `RED_BED` -> `ITEM_BED`
- `RED_MUSHROOM` -> `ITEM_RED_MUSHROOM`
- `REPEATER` -> `ITEM_REPEATER`
- `STONE_AXE` -> `ITEM_STONE_AXE`
- `STONE_HOE` -> `ITEM_STONE_HOE`
- `STONE_PICKAXE` -> `ITEM_STONE_PICKAXE`
- `STONE_PRESSURE_PLATE` -> `ITEM_PRESSURE_PLATE`
- `STONE_SHOVEL` -> `ITEM_STONE_SHOVEL`
- `STONE_SWORD` -> `ITEM_STONE_SWORD`
- `STRING` -> `ITEM_STRING`
- `TORCH` -> `ITEM_TORCH`
- `WHEAT_SEEDS` -> `ITEM_SEEDS`
- `WOODEN_AXE` -> `ITEM_WOODEN_AXE`
- `WOODEN_HOE` -> `ITEM_WOODEN_HOE`
- `WOODEN_PICKAXE` -> `ITEM_WOODEN_PICKAXE`
- `WOODEN_SHOVEL` -> `ITEM_WOODEN_SHOVEL`
- `WOODEN_SWORD` -> `ITEM_WOODEN_SWORD`

Não se afirma suporte a variantes não representadas pelo ItemStack local.
Foram excluídos os casos ambíguos (por exemplo, grama curta/alta), blocos
com comportamento de dispensador especial e itens do sistema tecnológico
sem equivalente vanilla.

A bancada App verifica cada um dos 81 ids novos nas seis orientações,
quatro ticks até a ejeção de exatamente uma unidade; quando há mais uma
unidade disponível, ela permanece no slot. A pilha conserva nome, desgaste
e encantamentos representáveis; colmeia/ninho com identidade real é
transferido para drop sem duplicar o registro. Na bancada original, treze casos especiais
continuavam retidos. Na união posterior, escudo ganha handler específico:
12 ficam retidos, todos os treze ficam fora da classificação genérica, e seis pulsos pendentes cruzam a primeira reabertura.

Nenhuma mudança no tick, física, geometria, saves ou atualizador; a única
mudança de produção é a lista explícita consultada uma vez na ativação.
