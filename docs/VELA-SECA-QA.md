# Vela comum seca — QA isolada
Mojang confirma ingredientes favo/linha, acendimento por isqueiro, máximo 4 por bloco, 3 pontos de luz por vela e extinção por interação:
https://www.minecraft.net/en-us/article/taking-inventory--candle
Yarn Java 1.21.1 expõe contagem, lit, waterlogged e STATE_TO_LUMINANCE, além de canPlaceAt/canReplace:
https://maven.fabricmc.net/docs/yarn-1.21.1%2Bbuild.3/net/minecraft/block/CandleBlock.html

Candidato limitado ao mundo descartável assinado: oito estados secos, receita 1 linha acima de 1 favo, contador sem quinto empilhamento, acende com isqueiro (desgaste único em Survival), apaga de mãos vazias, quebra/perda de suporte devolvem a contagem. O formato v87/CND1 protege o novo ID, inclusive em portadores existentes; saves sem vela permanecem no formato anterior. Usa modelos/texturas originais somente da instalação local, sem asset embutido; fallback reusa a arte placeholder da tocha. Três novas camadas por enquanto isoladas do atlas Geral18 e do barril OPEN.

Suporte conservador a superfícies plenas e laje superior, envelope de seleção aproximado; não foi verificada a forma de suporte central e hitbox Java exatas. Próximas fases: água/não acender submersa, extinção por água, projéteis/bola de fogo, fogo/partículas, bolo e cores, auditoria do arranjo da receita e física contra Java local. Nenhuma aprovação de tela ou FPS.
