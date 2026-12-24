# TechCraft: lâmina e empurrão da água
Esta é uma prévia independente da #151; não substitui a sua instalação nem
seus mundos. Extraia o ZIP à parte e use `Iniciar-agua-lamina.cmd`.

1. **QA rio encosta 1**: siga a água do alto até o pé da queda. Veja se as
   faces escorrem na direção certa e se o fluxo fica com aspecto de lâmina,
   sem reflexo de água parada cobrindo a queda.
2. **QA Corrente empurra**: assim que abrir, solte as teclas e observe se o
   jogador é levado pela corrente. Não ative o voo. A força aparece na água
   que toca o corpo, inclusive quando o centro dos pés ainda está na margem.

Referência: comparação do render e nove vetores de fluxo no cliente oficial
Minecraft Java 1.21.1. A forma da queda conserva a geometria da #151; os
ajustes visuais corrigem as laterais e a iluminação da lâmina em movimento.
Os vetores são reimplementados em Rust. A integração da velocidade do
jogador continua a do TechCraft, e os rios naturais mantêm direção própria
nos patamares gerados. Esta rodada não aferiu FPS no seu Acer.

Não contém arquivos da Mojang. As texturas, se disponíveis, são importadas
da sua instalação no início. Atualizador desativado para esta prévia.
