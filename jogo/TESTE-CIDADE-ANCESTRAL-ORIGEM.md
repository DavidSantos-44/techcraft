# Readaptação focal do PR #154 (Astra via Muse)

Base auditada: eee57325105e9a8f5b79e029160d28bb7861a460. Mantém IDs
3100–3105, atlas, geração de voxels, sensores, guardião, tesouro e
feature `qa-cidade-ancestral`; nenhuma promoção para jogo comum.

**Referência Java 1.21.1**: inspeção em memória/temporário do servidor
oficial (51.627.615 bytes, SHA1
59353fb40c36d304f2035d51e7d6e6baa98dc05c) e mappings oficiais (SHA1
03f8985492bda0afc0898465341eb0acef35f570), validados pelo manifesto
Mojang e removidos. Nenhum código/arte original no repo. Métodos
WardenSpawnTracker.tick/increaseWarningLevel/tryWarn e
SculkShriekerBlockEntity.tryShriek/canRespond confirmaram:

- CAN_SUMMON só habilita rastreador na origem natural; colocado/spread
  emitem grito local de 90 ticks, sem tocar aviso, recarga ou trevas.
  [Changelog Mojang 22w13a](https://feedback.minecraft.net/hc/en-us/articles/5203304085517-Minecraft-Java-Edition-Snapshot-22w13a)
  e [descrição oficial do bloco](https://www.minecraft.net/en-us/article/sculk-shrieker).
- Rastreador máximo 4, recarga 200 ticks; decréscimo verifica o contador
  >=12000 **antes** de incrementar (12001º tick após o aviso zerar).
  Warden na caixa 48×48×48 veta aviso. Constantes da versão:
  [Yarn 1.21.1](https://maven.fabricmc.net/docs/yarn-1.21.1%2Bbuild.1/constant-values.html).

**Escopo**: mesma implementação existente, sem reescrever vibração,
responsabilidade de projéteis, multiplayer, seleção/delay de spawn,
gamerules/dificuldade, trevas ou IA do Astra; não afirmar paridade
completa. Recarga local mantém limite 64 simultâneos da bancada.

Proveniência positiva em metadado do chunk: a rotina de ruínas marca
somente o gritador que ela própria gera, sem alterar os voxels. A edição
real por `World::set_block` ou `set_block_quiet` não concede origem;
quebrar remove a marca. Devido à ambiguidade do CTS1 antigo, um bloco
editado sem prova positiva nunca ganha CAN_SUMMON pela coordenada.
A extensão opcional NAT1 fica **dentro do rodapé QA CTS1**, não muda a
versão DVXL/global; leitor novo aceita CTS1 antigo, mantém avisos e
relógios sem inferir origens ambíguas. O leitor antigo recusa com
segurança a nova cauda; não reutilizar saves QA em builds misturados.
A seção positiva guarda apenas naturais de chunks editados; o leitor
valida a planta original e o bloco efetivo sem regerar terreno salvo.
Temporizadores locais também persistem. Chunks não editados são
reconstituídos pelo mesmo gerador natural.

Testes: set_block/quiet no próprio local da cidade, três avisos naturais,
save/reopen, dois alarmes locais sem alimentar aviso e quarto natural;
quebrar/recolocar mesma posição continua não natural após reabrir.
Catalisador não altera warning. Recarga 199/200, local 89/90, decréscimo
12000/12001, guardião próximo veta. CTS1 legado e caudas inválidas com
CRC recalculado recusam origem; App real já utiliza entrada de grito.

Bloqueio de compilação preexistente na integração Muse: a suíte externa
`cidade_ancestral` alcança o limite de recursão do encadeamento de
constantes do atlas (`texture::ATLAS_LAYERS`), também reproduzido em
`camaras`. Não se altera recursão nem atlas nesta branch. A correção
da âncora pertence ao combinado; o gate focal usa testes no módulo
de codec e entrada do App.

## Isolamento do perfil QA

A geração e o streaming comuns não chamam mais o gerador ancestral.
`generate_cidade_qa_chunk` é a entrada explícita do preparador existente
`astra_cidade`, recalcando a luz e registrando os chunks preparados.
A cauda opcional CQA1 após NAT1 guarda somente a prova positiva dos
chunks explicitamente carimbados; valida a planta original e recupera
metadado, não voxels. Não inventa proveniência para saves anteriores.
A ambiência e o saque das torres exigem chunk preparado; um baú comum
coincidente com a coordenada não concede itens. Um save antigo sem esta
prova preserva os blocos editados e seu inventário, mas não autoriza
saque ancestral novo. Não há geração automática de cidades em mundos
normais, nem expansão automática do cenário de QA além do preparado.

CTS1 envolve somente estado ativo, blocos QA editados, cenário provado,
itens/encanto Passo Velado ou carriers não resolvidos (mesma política
conservadora de CAM1 para caixas e buffers fora da inspeção). Em ausência
disso, o envelope anterior é devolvido byte por byte. Leitura bare
recusa claims observáveis; quando CTS1 envolve CAM1, cada envelope ainda
valida o próprio domínio. Não muda a versão global nem seus formatos.
