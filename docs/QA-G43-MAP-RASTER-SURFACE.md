# G43 superfície de raster e textura — QA CPU

Base MCQ1 blank dual green: `6939388a6770dba1e3f2176bdb5edf01a3f35d81`.
Nenhum ID, save, launcher ou render loop normal alterado.

Referências Java 1.21.1: [Yarn HeldItemRenderer](https://maven.fabricmc.net/docs/yarn-1.21.1%2Bbuild.1/net/minecraft/client/render/item/HeldItemRenderer.html),
[MapRenderer](https://maven.fabricmc.net/docs/yarn-1.21.1%2Bbuild.1/net/minecraft/client/render/MapRenderer.html),
[constant values](https://maven.fabricmc.net/docs/yarn-1.21.1%2Bbuild.1/constant-values.html).
Documentam renderização separada de mapa com uma/duas mãos; texturas de
fundo distintas; recurso de textura por MapId; constantes nominais de
escala .38 e 1/128, translações −.5,−.5,0. Não documentam a ordem das
matrizes, o gesto dos braços, pose/câmera, limites completos do fundo,
profundidade, decoração nem a escolha entre os fundos. Campos numéricos
sem nome semântico não são usados como geometria de Java.

Porta Rust original: quad neutro map-space 128×128 pixels, duas
triângulos, UV superior esquerda. Fundo e checkerboard são referências
ao catálogo extraído do JAR local, sem modificar, recortar, combinar
ou reamostrar as imagens. A seleção do fundo é parâmetro explícito do
chamador; nenhum fallback de arte. O raster RGBA é gerado a partir de
MPC2, sem shader de pose visual.

Cache limitado a um mapa: converte no primeiro uso, compara testemunha
completa de bytes packed em usos posteriores, jamais se apoia só em
MapId/revision (que podem coincidir após mudança de mundo). Primeiro
upload 65536 bytes, sem mudança 0, uma linha alterada 512, três linhas
contíguas 1536. Preflight de todas as cores alteradas precede mutação;
paleta não auditada recusa sem publicar surface. O plano de transferência
de linhas completas tem stride512, alinhado 256 para futuro staging
wgpu. GPU espelhada simulada em teste, não upload real. Falha/abandono
de envio ou perda de device necessita invalidar o cache; o consumidor
runtime ainda não existe. Não há composição com alpha/gamma, pose,
modelo de mão, decoração, renderizador, jogo D ou teste visual.

Fixture JAR sintética criada durante teste, bytes intactos, nenhuma
arte do cliente baixada ou embutida. Fonte local real ainda indisponível.
