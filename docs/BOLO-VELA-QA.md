# Bolo com vela comum seca — candidato QA
Mojang confirma bolo com vela, acender/apagar e a leitura de bolo comum (14 inteiro e −2 por fatia):
https://www.minecraft.net/en-us/article/taking-inventory--candle
https://www.minecraft.net/en-us/article/taking-inventory--redstone-comparator
Yarn 1.21.1 CandleCakeBlock expõe lit, getCandleCakeFromCandle, isHittingCandle, onUse/onUseWithItem, getPickStack e getComparatorOutput:
https://maven.fabricmc.net/docs/yarn-1.21.1%2Bbuild.3/net/minecraft/block/CandleCakeBlock.html

Candidato na bancada assinada da vela seca: só bolo intacto aceita uma vela, consome apenas uma em Survival. Isqueiro acende (3 luz), mão vazia no pavio apaga, primeira fatia reaproveita cálculo de fome/saturação do bolo aprovado, deixa bolo com uma mordida e devolve uma vela como drop. As próximas fatias não devolvem vela. Retirar apoio do bolo remove e devolve somente vela, não bolo. Usa modelos Java locais, sem arte embutida nem camada/item novo; CNC1/v90 protege os dois BlockIds novos, preserva CND1/v87 e BAR1/v77 quando presentes, saves sem bolo-vela mantêm versões anteriores.

Envelope de seleção do pavio, hit relativo y>0.5, pick stack e valor 14 do comparator do bolo com vela são candidatos QA até prova Java exata. Comparator do bolo comum 14 − 2×fatias tem fonte primária, mas também restrito à bancada neste ramo. Água, cores, partículas, bola de fogo, colisão exata e comportamento completo de offhand não foram ativados. Nenhuma aprovação visual/FPS.
