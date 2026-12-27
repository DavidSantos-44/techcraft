# Nenúfar — nova peça nativa, QA opt-in

[Mojang, Lily Pad](https://www.minecraft.net/en-us/article/taking-inventory--lily-pad)
confirma água, gelo, obtenção na pesca e ocorrência no pântano;
[notas oficiais do snapshot de open-water fishing](https://feedback.minecraft.net/hc/en-us/articles/360041042172-Minecraft-Java-Edition-Snapshot-20W13A)
confirmam que nenúfares não invalidam as camadas livres acima do
volume de pesca. O valor preciso do contorno Java 1.21.1 não foi
independentemente verificado.

`qa-lily-pad` adiciona bloco/item próprios 3690 (faixa livre auditada),
uma camada nova ao fim da base aprovada, mapa local lily_pad,
fallback procedural original, colisão fina, colocação Survival sobre
fonte de água ou gelo e rejeição de fluxo, falta de apoio, célula
ocupada, célula não residente ou interseção com jogador. O suporte
removido por balde/fluido/edição derruba uma pilha única; o save é
nativo, e o leitor compilado sem a feature recusa o novo ID.

A matriz de pesca tipada passa a resolver a entrada de lixo já
existente (peso 17, sem reroll nem troca de probabilidade), e o
volume acima aceita nenúfar; não altera o relógio de pesca nem
promete aquisição normal de tesouros ainda não suportados. O barco usa sua caixa de colisão atual para passar pelo
nenúfar e removê-lo uma vez; a verificação é por célula do contato,
não varredura global, e paredes continuam bloqueando. O bioma
Pântano não existe nesta base; geração natural fica explicitamente
para etapas posteriores.

Sem promoção padrão, sem assets de terceiros, sem prova visual no Acer.
