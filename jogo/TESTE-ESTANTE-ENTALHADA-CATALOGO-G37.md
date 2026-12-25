# Catálogo visual separado da bancada App G37
Carrega unicamente uma pasta ou JAR local Java 1.21.1 selecionado,
exige a receita, o blockstate, modelos e parents locais, e PNGs 16×16
de todas as texturas referenciadas. Produz 256 estados diferentes e
uma extensão de atlas separada, com o prefixo anterior intacto.
O código não é chamado no startup e não altera registro/atlas normal.
O teste usa geometria e PNGs sintéticos, tanto pasta quanto ZIP real;
não afirma que o JAR do David foi acessado. A instalação local do
jogador é necessária antes de integrar modelos na malha visível.
