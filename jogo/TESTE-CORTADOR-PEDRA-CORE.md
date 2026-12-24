# Cortador de pedra (somente núcleo QA)
Fontes primárias: [Mojang Java 1.14](https://www.minecraft.net/en-us/article/village---pillage-out-java-) e [Stonecutter](https://www.minecraft.net/en-us/article/block-week--stonecutter). Estação adicionada em Village & Pillage, receita 3 pedra + lingote de ferro, conversão de pedra em formas, 1 bloco → 2 lajes. Sem receitas/artes Mojang incorporadas.
O catálogo é derivado apenas de JSON local (tipo minecraft:stonecutting, entrada explícita e result id/count exatos). Até seis pares representados; não cola variantes por aliases. Se arquivo ausente, receita inexistente. Testes usam JSON sintético, nenhum JAR baixado.
A implementação é um contrato conservador de transação: preview sem consumir, cursor completo, shift por uma unidade integral, recusa se espaço parcial, retorno da pilha exata ou resto ao chamador. Não afirma ordem Java de quick-move nem semântica de metadata (pilhas nomeadas ou especiais são recusadas para corte). Ao fechar, apenas entrada retorna; não materializa preview.
Não há BlockId/ItemId, registro, UI, save, geração, receita de fabricação de estação ou ativação em binário comum. Feature só em teste. Aguardar IDs e prova App antes de integração.

## UI QA em G25
Yarn Java1.21.1 [constantes](https://maven.fabricmc.net/docs/yarn-1.21.1%2Bbuild.1/constant-values.html): grade de 4×3 receitas, 16×18, deslocamento 52/14 e scroll 54 com thumb 15×12. [NeoForge 1.21.1](https://github.com/neoforged/Documentation/blob/main/versioned_docs/version-1.21.1/resources/server/recipes/builtin.md) confirma o formato do recipe JSON.
O teste App abre uma sessão privada (não um bloco registrado), exercita clique real, escolha, cursor, Shift, scroll/clamp, fechar e salvamento com entrada emprestada. O painel é lido de pacote local; a prova usa PNG sintético. Posição dos slots de entrada/saída, cor dos botões e desenho do scroll são candidatos QA e não reivindicam paridade visual exata; a grade usa constantes comprovadas. Ainda falta fonte primária autorizada de dimensão da caixa/posicionamento do bloco; IDs reservados 993–996/975 e V118 não são escritos/registrados. Nenhum mundo normal pode abrir essa sessão; sem nova versão de save.

[ItemStack JSON NeoForge 1.21.1](https://docs.neoforged.net/docs/1.21.1/items/) confirma count opcional com padrão 1. A laje exige count2; componentes e contagens inválidas continuam recusados.

## Geometria factual Java 1.21.1 (QA isolada)
Fonte: [manifesto oficial Mojang 1.21.1](https://piston-meta.mojang.com/v1/packages/467f556e32880aa59b8eb2d209e83d96202cf94a/1.21.1.json). SHA1 verificados da distribuição server (59353fb40c36d304f2035d51e7d6e6baa98dc05c) e server mappings (03f8985492bda0afc0898465341eb0acef35f570), lidos em RAM; nenhum byte de asset/áudio/bytecode incorporado ao projeto. Fatos de interface/estado:
- StonecutterBlock: uma propriedade horizontal FACING, default north. getStateForPlacement usa UseOnContext.getHorizontalDirection().getOpposite(); contexto sem jogador retorna north. Entity.getDirection usa Direction.fromYRot: floor(yaw/90+0.5)&3, ordem south/west/north/east; rejeitamos entradas não finitas/fora do domínio i32. Não inferir via pitch/vetor dominante (empates diferentes). Referência de yaw é Java em graus; adapter futuro para TechCraft deverá converter o ângulo da câmera e testar empates.
- Caixa de seleção local [0,0,0] a [16,9,16]/16. getShape retorna essa única caixa independentemente de FACING. BlockBehaviour.getCollisionShape usa a mesma caixa com hasCollision verdadeiro: defaults de Properties são verdadeiros, registro Blocks.STONECUTTER não chama noCollission. useShapeForLightOcclusion=true, isPathfindable=false, RenderShape=MODEL; lâmina visual não amplia colisão.
- BlockModelGenerators.createStonecutter usa createHorizontalFacingDispatch: north 0°, east 90°, south 180°, west 270° no eixo Y. Rotação/mirror do estado delegam à direção, não mudam caixa. O modelo e sua lâmina continuam recursos locais do jogador: ler blockstates/stonecutter.json e models/block/stonecutter.json pela pipeline explícita existente; não fabricar geometria/arte caso faltem.
- O módulo geométrico é compilado exclusivamente no mesmo feature+test da UI anterior. Não adiciona BlockId, ItemId, atlas, V118, registro, mundo natural, crafting ou save; não registra no normal. A integração posterior requer IDs livres confirmados, mapeamento explícito dos quatro estados, carga/bake local do modelo, regras de colocação e interação App, receita real e provas do save compatível. O antigo UI/core não foi reescrito.


## Readaptação ac535 / auditoria 94ce
Deltas originais 836ce4c+fe132461 portados por hunk, não substituídos por
módulos anteriores. Muse adicionou trim; catálogo e entrada transitória
recusam esse componente sem perder pilha. V118 agora é golfinho e Item975
Ametista; Block993..996 não são reusados. Root reservou provisoriamente
somente para QA Block3700..3703 / Item3700, condicionado a prova.
Nesta etapa **não são registrados**. O teste de prealocação mede toda a
registry combinada CAM/CTS/V111/jukebox/lobos; a prova compara atlas e
bytes DVXL exatos quando o core está on/off. ac535/94ce têm blobs
idênticos em block.rs, item.rs, texture.rs, lib.rs, vanilla_data.rs,
texpack.rs e render/mod.rs; audit estática mostra registry termina no
sino3600, faixas dinâmicas anteriores abaixo. Não publicar ou alterar
main. Próximo passo será perfil privado com fail-closed, modelo local
integral e teste entrada física, só se não houver colisão; o harness
já prova UI e geometria de modo separado sem fingir um bloco real.
