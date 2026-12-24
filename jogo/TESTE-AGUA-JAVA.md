# Água: referência Minecraft Java 1.21.1

Fonte primária: manifesto oficial 1.21.1 e cliente original de SHA1
`30c73b1c5da787909b2f73340419fdf13b9def88`. As regras observadas foram
reimplementadas em Rust. Nada do cliente ou dos mapeamentos vai no pacote.

- A água busca o caminho horizontal com descida mais próxima, testando
  até quatro passos além do primeiro vizinho. Empates mantêm todas as
  alternativas; sem descida encontrada, espalha para os lados livres.
- Na superfície, a altura deriva da quantidade / 9. Água acima preenche
  o bloco. Cantos usam os vizinhos do mesmo nível: peso 10 a partir de
  0,8, peso 1 para alturas menores e ar; sólido não pesa. Água um nível
  abaixo não rebaixa artificialmente a borda; uma queda tem corpo.
- Este candidato não prova paridade completa: falta comparar estados e
  vetores no cenário equivalente executado no jogo original e a imagem
  final (textura/orientação/luz) no Windows. Blocos parcialmente
  ocupados e água junto a lava ainda precisam de testes específicos.

Gates: duas cenas sintéticas de física; dois ensaios de alturas; água
existente/gelo; verificar 30 replays de carga do #150, sem reaproveitar
os hashes da malha/cascata antiga como verdade do Minecraft. Inspecionar
cascata real no QA com fonte acima, degrau, pé e conexão; se o bloco de
água não existe, não esconder isso fabricando uma rampa visual.

A rotina original de render foi executada em um pequeno harness, em
JVM sem display: fonte 0,88888890; canto na borda do ar 0,74074078;
canto com fluxo 0,71794879; coluna 1,00000000; queda 0,88888890;
queda entre paredes 0,88888896. No original, custo de rota para
aberturas a 2/5/6 voxels da fonte foi 1/4/1000 (sem queda encontrada).
Esses valores não substituem comparação de textura, iluminação
e FPS na tela, nem testam paridade de plantas, formas e waterlogging.

Na janela de cascata seed 10972397103727567392, X379 Z−231,
as seis células avulsas da margem não são geradas. Os 167 voxels
restantes ocupam 59 colunas em um componente conectado por faces.
O circuito continua atravessando a emenda dos chunks. O resultado
não atribui equivalência visual a partir da contagem de voxels.

## Prévia Windows

Abra `Iniciar-agua-java.cmd` em uma pasta separada. Abra primeiro **QA rio
encosta 1** para ver o desnível junto à costura de chunks, acompanhando a
água de cima até o pé. Depois, **QA agua subterranea**, para ver a queda
perto da rocha sem alagar o chão seco de outro túnel. Não substitua saves.
Se o jogo localizar os arquivos da sua instalação Java, usa as texturas
de água de lá; a prévia não inclui nenhum desses arquivos.
