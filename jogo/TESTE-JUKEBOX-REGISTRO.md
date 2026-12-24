# Registro experimental da jukebox (ainda sem App)

Base do núcleo JBX1/JBF1. Feature experimental-jukebox default off,
sem pacote/geração padrão. Bloco 649, item743, discos744–762 de
pilha 1. Itens 727–742 não registrados na base. Registro de bloco é
denso: na base isolada os 18 slots antes do 649 são somente o mesmo
Def de ar que a consulta a ID desconhecido já devolvia. Nenhum
item/receita/geração para eles. **Na integração as definições reais
631–648 substituem esses slots**; não copiar o padding sobre uma
branch que já contém as outras frentes.

Receita usa Recipe/ingredientes do jogo, 8 tábuas comuns/pinheiro
(mistura e tag local) + diamante central. Mapeia nomes/data locais
block.minecraft.jukebox, item.minecraft.music_disc_*; loot/modelos
seguem leitor local existente. Não cria disc drop de mobs nesta fatia.

Arte: duas camadas de bloco e 19 discos. Adição no fim do atlas da
branch, remapear constantes na integração (não assumir números
globais). Cerca de 336 KiB de RGBA64 na inicialização, não custo
por frame. Fallback cinza próprio, apenas marcador de QA, não
claimed original. Leitura do arquivo local substituirá essas camadas
uma vez. Fixture PNG sintética em jar sintético exige 21 camadas
e 19 ícones distintos; nenhum asset Mojang no repo/pacote.

Gate: IDs e espaços reservados, recipe real com tábuas mistas,
wrapper legado, fonte local e ícones, compilação sem feature. Não
habilitar registro no jogo entregue até conectar App/transporte,
validar catálogo local real e concluir a persistência v67.
