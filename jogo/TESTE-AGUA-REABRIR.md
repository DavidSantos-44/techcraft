# Prévia: água na fronteira ao reabrir

Abra `Iniciar-teste-da-agua-reabrir.cmd` em pasta nova. São dois mundos de teste, já salvos no ponto da fronteira entre chunks:

1. **QA fronteira seca**: não existe mais fonte. O bloco dourado, perto da borda da plataforma, deve ficar seco depois que os chunks ao redor carregarem.
2. **QA fronteira com fonte**: há uma fonte legítima ao lado da borda. Ela deve permanecer e manter a água junto ao marcador. Feche e reabra para conferir os dois casos.

A mudança só retoma o fluxo derivado quando o vizinho está disponível na reabertura. Não muda o tempo de escoamento normal nem manda drenar lagos. Atualizador desligado; use apenas os mundos do teste.
