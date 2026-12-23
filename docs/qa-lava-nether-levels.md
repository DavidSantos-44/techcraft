# Prova headless: sete níveis de lava do Nether

Cliente oficial Java 1.21.1 SHA-1
`30c73b1c5da787909b2f73340419fdf13b9def88`. A auditoria factual
confirmou o decremento da quantidade em 1 por bloco no Nether e
2 nas outras dimensões, sem guardar código ou recursos.

A feature `qa-nether-lava-levels` só altera a biblioteca compilada
com `cfg(test)`: IDs de diagnóstico 975–981, sete níveis horizontais
no solver real do Nether, três nas outras dimensões. A fonte e a
queda usam os IDs existentes. Os sete fluxos têm alturas decrescentes
e forma não cúbica. A água e os estados antigos não recebem IDs novos.
A prova remove a única fonte e verifica a secagem, além de conferir
a emissão luminosa da tabela real em cada nível.

Uma integração que importa a biblioteca normal com a mesma feature
demonstra que os sete IDs continuam ausentes e a extensão está
desligada. Nenhum binário de jogo, launcher, save ou formato novo
é habilitado; os IDs ficam reservados para uma próxima fase.

Faltam ainda o codec que rejeite versões antigas sem perder blocos,
a migração dos fluxos legados, a altura/cantos Java completa e o
atraso variável. Esta prova não é uma entrega jogável.
