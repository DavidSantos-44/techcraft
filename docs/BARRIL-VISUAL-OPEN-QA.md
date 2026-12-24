# Barril — visual OPEN local (QA isolada)
Java 1.21.1 tem FACING e OPEN no BarrelBlock e setOpen/onOpen/onClose no BarrelBlockEntity:
https://maven.fabricmc.net/docs/yarn-1.21.1%2Bbuild.3/net/minecraft/block/BarrelBlock.html
https://maven.fabricmc.net/docs/yarn-1.21.1%2Bbuild.1/net/minecraft/block/entity/BarrelBlockEntity.html

O bake usa os seis pares facing/open do blockstate local, carrega a tampa barrel_top_open em uma camada adicional e mantém o modelo fechado se o modelo aberto falhar. Sem PNG aberto, copia exatamente a tampa fechada, sem criar arte alternativa. O estado derivado de um único visualizador local não entra no formato DVXL v77, nem altera bloco, inventário ou luz; fechar, substituir e descarregar limpam o estado. Cada mudança solicita atualização somente do chunk proprietário; a mesma abertura não repete. Snapshot captura o estado; a versão existente descarta trabalho anterior. O caminho experimental de reuso invalida a base quando o estado diverge. A textura e os modelos originais do usuário só são consultados em runtime.

A bancada usa fixtures próprias e verifica as seis direções, seleção da tampa, um snapshot de borda negativa, remalha, áudio e bytes idênticos mesmo salvo com GUI aberta. Nenhuma prova visual no Acer, nenhum valor de FPS ou equivalência temporal do tick Java é afirmado. Sem inclusão no Geral18, sem distribuição de assets.
