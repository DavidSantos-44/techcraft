# Protocolo do TechCraft

Decisão do David registrada na [issue #7](https://github.com/DavidSantos-44/techcraft/issues/7#issuecomment-7721729339), em 14/12/2026, 23h54 BRT. Esta versão substitui o modelo de revisão cruzada.

## Responsabilidades

- **David** é o dono do projeto. Valida o jogo no Acer Nitro 5 e decide mudanças de rumo.
- **Dot** assume código, revisão, testes, medições, branches, PRs, merges, workflows, prévias, releases e atualizador. Não há dependência de outro agente para revisar ou publicar. Pode executar frentes independentes em paralelo sem misturar a validação.
- Nenhuma mudança de conta, senha ou pagamento, nem publicação fora do repositório, sem aprovação explícita do David.

## Entregas

1. A frente tem dono, critério de pronto e reprodução escritos na issue ou PR. Desenvolver em branch isolada; integrar na `main` por PR, com SHA e testes conferidos. Não misturar frentes que precisem de testes de tela diferentes.
2. Não usar CI verde como aprovação visual ou de FPS. Registrar resultados reais, onde foram medidos e o que falta validar. Dar prioridade a defeitos que quebram o uso normal; registrar os menores e seguir.
3. Cada correção pronta recebe prévia ou release testável com nome/versão distintos e roteiro curto. As prévias isolam os saves e desativam o atualizador. Publicar release e atualizar a distribuição padrão somente depois de validar a experiência relevante na tela do David.
4. Quando houver bloqueio, registrar causa e condição de desbloqueio e avançar nas frentes independentes. O David não precisa executar comandos de integração, disparar builds ou copiar código.

## Direção e limites

- Jogo-base antes dos mods. Minecraft Java vanilla é referência de comportamento, com exceções já decididas: geografia e hidrografia realistas, ecossistema vivo e ambiência forte. Depois, suporte a mods refeitos com sistemas unificados.
- Visual na direção Bedrock/Minecraft Dungeons. Alvo de 180 FPS no Acer Nitro 5 (Ryzen 5 5600H, GTX 1650 4 GB, 16 GB). Não cortar qualidade para ganhar FPS sem mostrar o custo. Shift corre, Control agacha, F11 alterna tela cheia.
- Ler texturas, sons, modelos, nomes pt-BR, receitas, loot e tags da instalação do David em runtime. Converter uma vez na inicialização; nenhuma leitura ou conversão por frame. Não embutir ou redistribuir assets de terceiros. Implementar código e arte faltantes de forma original.
- Comunicação em pt-BR. Ordem inicial sob responsabilidade solo: água de balde, spawn seco, árvores e vilas, gelo e rios gerados, depois o restante do jogo-base.
