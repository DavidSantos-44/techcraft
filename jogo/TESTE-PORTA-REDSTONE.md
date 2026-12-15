# Porta de madeira e redstone (mundo descartável)

Na prévia **QA Porta de madeira e redstone**, a porta à frente começa fechada manualmente, embora a alavanca ao lado esteja ligada. O controle é a porta aberta de outro lado, sem circuito.

1. Abra o mundo de teste e confira que a porta ligada continua fechada após reabrir.
2. Desligue a alavanca com botão direito, ligue de novo e confira que as duas metades se abrem juntas. Desligue: as duas fecham.
3. Com a alavanca desligada, abra a porta manualmente. A porta sem circuito não deve mudar em nenhum passo.
4. Com o circuito ligado, feche a porta manualmente, salve e reabra esta prévia. Ela deve continuar fechada até a próxima transição do sinal.

Só use o save descartável fornecido. A v29 é gravada **somente** enquanto houver porta energizada; um executável v28 recusa abrir e sobrescrever v29. Não associe a edição ao seu mundo habitual ou tente trocar o arquivo entre prévias.

Referência: Minecraft Java 1.21.1, JAR oficial e mapeamentos Mojang (`DoorBlock`): abrir/fechar manualmente altera OPEN, sem alterar POWERED; a entrada de uma ou outra metade altera os dois na transição. TechCraft reutiliza as regras de potência que já tem, sem prometer todas as conexões Java. O exemplo reabre e roda o circuito sem janela; aparência no PC ainda não medida.
