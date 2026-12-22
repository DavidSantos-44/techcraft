# Comércio com aldeão: sessão de dois slots reais

## Escopo
- O botão direito no aldeão abre a tela de comércio (lista e duas entradas/resultado, mochila). Selecionar a oferta realoca pilhas, **não** realiza troca.
- O resultado é recalculado das entradas. Clique no resultado paga um lote; Shift+clique entrega lotes inteiros que couberem no inventário. Custos incompletos, cursor incompatível, estoque esgotado e mochila cheia não gastam recursos.
- Q sobre entrada/mochila retira uma unidade; Ctrl+Q retira pilha (controle agachar do TechCraft). Q no resultado só retira lote pago. Q com cursor ocupado ou sobre a lista não realiza troca.
- Esc/E, fechamento automático por aldeão morto/distante e salvar devolvem as duas entradas e o cursor, descartando só o excedente no chão. O resultado virtual não é persistido nem materializado gratuitamente. O save já grava os usos/XP do aldeão; nenhuma nova versão.
- O formato de oferta representa um segundo custo opcional, sem inventar novos preços/profissões. A arte dos itens usa o mesmo pacote local (nada distribuído); painel ainda é geometria própria. A paridade da economia, de reputação, preços e da interface visual completa do Java não foi comprovada.

## Referências de comportamento
- Java 1.21.1, mapeamentos Yarn: [MerchantScreenHandler](https://maven.fabricmc.net/docs/yarn-1.21.1%2Bbuild.1/net/minecraft/screen/MerchantScreenHandler.html) (switchTo, quickMove, onClosed).
- [MerchantInventory](https://maven.fabricmc.net/docs/yarn-1.21.1%2Bbuild.1/net/minecraft/village/MerchantInventory.html) (setOfferIndex, getTradeOffer).
- [TradeOffer](https://maven.fabricmc.net/docs/yarn-1.21.1%2Bbuild.1/net/minecraft/village/TradeOffer.html) (custos independentes, segundo opcional, depleteBuyItems).
- [Village & Pillage](https://www.minecraft.net/en-us/article/village---pillage-out-java-) (lançamento original da revisão das trocas).

As referências descrevem a estrutura pública, não são cópia de código Mojang nem prova de todos os detalhes de 1.21.1. A tabela anterior fica preservada até auditoria da referência local.

## QA
No mundo descartável, fazendeiro com trigo. Clique na linha trigo → esmeralda, confira entrada real e nenhum pagamento ainda. Pegue a saída. Repita com Shift+clique, com mochila cheia, Q e fechamento. A troca paga deve aparecer no estoque e XP após reabrir. Testes automatizados abrem por raio de interação real e percorrem esses fluxos, incluindo salvar com saída pendente. Não requer save pessoal.
