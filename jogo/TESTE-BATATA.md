# Prévia: batata cultivável

Abra `Iniciar-teste-da-batata.cmd` em pasta separada e entre em **QA batata e fornalha**. A cena já tem duas batatas, farinha de osso, carvão, canteiro e fornalha. No mundo normal de Sobrevivência, batata é drop raro de zumbi morto pelo jogador.

1. Clique com a batata na terra arada. A pilha só diminui se o plantio funcionar.
2. Aguarde o crescimento ou use farinha de osso; planta madura não gasta adubo. Colha, replante e confirme que a terra arada permanece.
3. Asse batatas na fornalha comum. Com fome no Survival, a batata crua repõe 1 ponto e a assada 5. Salve e reabra um mundo com estágios diferentes no canteiro.
4. Para testar variedade de colheita, dê preferência a células diferentes; o rendimento local usa o mesmo hash determinístico por posição das outras culturas.

Apenas o ciclo de plantio e preparo: sem batata venenosa, fogueira, comércio novo, cultivo da vila ou reprodução com esse alimento nesta versão. A fonte rara de fallback usa o pool dos exemplos Mojang e não roda junto ao loot importado da instalação.

Referências: [Mojang: batata, colheita e fonte natural](https://www.minecraft.net/de-de/article/taking-inventory--potato), [Mojang: pool do zumbi](https://raw.githubusercontent.com/Mojang/bedrock-samples/main/behavior_pack/loot_tables/entities/zombie.json), [Microsoft: crua](https://learn.microsoft.com/en-us/minecraft/creator/reference/source/vanillabehaviorpack_snippets/items/potato?view=minecraft-bedrock-stable), [Microsoft: assada](https://learn.microsoft.com/en-us/minecraft/creator/reference/source/vanillabehaviorpack_snippets/items/baked_potato?view=minecraft-bedrock-stable). Os tempos e a distribuição não foram comparados na instalação Java.
