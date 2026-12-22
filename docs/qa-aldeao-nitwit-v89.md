# Aldeão nitwit — QA isolada V89

## Referência e alcance
- [Java Edition 1.19.1](https://www.minecraft.net/en-us/article/minecraft-java-edition-1-19-1) corrige a profissão indevida de nitwit (MC-146891).
- [The Wild Update Java](https://www.minecraft.net/en-us/article/the-wild-update-out-today-java) distingue desempregado e nitwit no conjunto de POIs; apenas profissão ausente busca postos adquiríveis.
- [Yarn 1.21.1](https://maven.fabricmc.net/docs/yarn-1.21.1+build.3/net/minecraft/village/VillagerProfession.html) confirma nitwit separado de NONE.
- [Villager jobs ranked](https://www.minecraft.net/en-us/article/villager-jobs-ranked) descreve roupa verde e impossibilidade de trocas.

A bancada cria explicitamente um nitwit adulto e um desempregado comum.
Só o comum adquire o posto livre e oferece trocas. O nitwit mantém leito
e rotina de sono, não disputa posto, não abre GUI de troca e não repõe
ofertas. Não se inventa profissão comercial, tabela, frequência de
spawn, mudança ao crescer, agenda especial nem nova geração natural.
A reprodução e movimentação anteriores permanecem, sem nova regra.

## Arte local e orçamento
Uma camada no fim do atlas deste ramo (após observer); nenhum ID anterior
muda. O loader compõe base + tipo plains + nitwit do arquivo instalado
do jogador uma única vez, somente se os três existem.
Se faltar qualquer uma das folhas, a arte nitwit é marcada indisponível;
não há roupa verde embutida nem inventada. O render neutro permanece
visível para a bancada sem pacote. A folha reservada transparente não
é desenhada sem composição local. O teste de composição usa unicamente
3 imagens sintéticas de cores próprias. Não há cópia/binário/asset
oficial no repositório, nem consulta ao disco a cada frame.

## Persistência e prova
V89 externo (VNT4/VNT1) contém somente os IDs vivos explicitamente nitwit;
corpo e versões anteriores preservados. Sem nitwit não escreve V89.
Rejeita registros desconhecidos, duplicados, crianças, saúde inválida,
profissão/XP/usos ou reposição incompatíveis. Testes com 15 rodapés,
mudança de dimensão, recusa de save inválido e duas reaberturas.

Bancada: dois aldeões, dois leitos, composteira e trigo. Aguardar o comum
pegar posto; tentar clique direito no nitwit (não abre comércio) e no
comum (abre). Salvar e reabrir, repetir. Arte de nitwit só pode ser
considerada fiel quando o loader lê as três folhas locais. Teste CI
não equivale à aprovação visual nem FPS no Acer.
