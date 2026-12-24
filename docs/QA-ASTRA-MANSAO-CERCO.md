# Revisão focal Astra #156 — mansão / cerco

Base `ac535057`, sem alterar IDs, versão global, gerador ou calendário de ondas.

* Java 1.21.1 (servidor oficial, SHA1 `59353fb40c36d304f2035d51e7d6e6baa98dc05c`, mappings `03f8985492bda0afc0898465341eb0acef35f570`): `WoodlandMansionPieces$WoodlandMansionPiece.handleDataMarker` chama `Mob.setPersistenceRequired` ao materializar Mage/Warrior/Allay. TechCraft já guarda entregas em StructureState e cria Evoker/Vindicator uma única vez, mas a persistência antiga cobre apenas aldeões/golens e invasores de ondas, perdendo moradores vivos de mansão ao sair.
* MNS1 acrescenta registros positivos de moradores vivos dentro do CER1 V125 já existente; cabeçalho 8 B, 41 B por morador. Sem moradores vivos, layout anterior idêntico; arquivo antigo não ressuscita morador cuja marca não prova sobrevivência. Nome/entidade original/estado salvo são restritos à planta determinística, espécie, marca de entrega, ID, saúde e pose. IDs internos de moradores incluem Y para impedir colisão de andares. O leitor anterior recusa a extensão desconhecida; não abrir em executáveis antigos. O caminho falível do App recusa registros sem origem antes de gravar.
* O teste seed42 ativa mansão determinística, mata um Evoker pelo loot real, guarda dano de outro, consome um item de baú, salva e reabre duas vezes sem duplicar prêmio. A suite cerco legado continua cobrindo vitória/derrota/dificuldade e formato V125.

## Diferenças verificadas que não são corrigidas silenciosamente

* `Raider.die` Java não aplica presságio imediato. Loot oficial do capitão Pillager fora de invasão contém uma ominous bottle de amplificador uniforme 0..4. TechCraft normal aplica presságio direto e inicia invasão entrando na vila. A garrafa CAM1 isolada suporta só nível I; não promover nem inventar cinco níveis/registro/metadados. Retirar legacy sem alternativa também quebraria a invasão comum.
* `Raid$RaiderType.spawnsPerWaveBeforeBonus`, por onda 1–7: Vindicator 0,2,0,1,4,2,5; Evoker 0,0,0,0,1,1,2; Pillager 4,3,3,4,4,4,2; Witch 0,0,0,3,0,0,1; Ravager 0,0,1,0,1,0,2. Totais base 4,5,4,8,10,7,12, sem bônus/riders. A composição legado diverge já na primeira onda; cavaleiro atual nasce após morte do Ravager, não o monta. Esta revisão não declara paridade da invasão nem altera regras sem representação de riders/bonus/persistência adequadas.
* A geração de mansões é procedural local, não reprodução NBT exata de Java. Esta revisão preserva a adaptação existente. Allays de mansão, patrulhas/postos persistentes, outras IA/loot e fidelidade estrutural total ficam fora do recorte. A prova de loot único é após ativação, não todas as possíveis substituições de bloco antes dela.

Nenhum asset/cartografia/dados do JAR foram copiados para o repo; somente fatos comportamentais auditados. Sem pacote, release, atualização ou main.
