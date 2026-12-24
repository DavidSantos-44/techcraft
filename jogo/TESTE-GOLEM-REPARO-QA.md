# Reparo de golem: QA isolada

Referência: Mojang, https://www.minecraft.net/en-us/article/iron-golem (lingote de ferro recupera vida); Yarn Java 1.21.1+build.3, https://maven.fabricmc.net/docs/yarn-1.21.1%2Bbuild.3/constant-values.html, `IronGolemEntity.HEALTH_PER_INGOT = 25`. Sem código, arte ou áudio extraído da instalação.

Transação em Rust: golem vivo real, selecionado pelo raycast App sem obstáculo, item válido; 25 HP limitado ao máximo existente de 100. Survival remove exatamente um lingote somente quando recupera vida; Creative mantém a pilha conforme política usual de materiais ilimitados. Sem alterar modelo, AI, ataque ou geração. Não se alega paridade de som, evento, estatística, mão secundária ou expressão facial. Registro nativo de vila já persiste saúde/identidade; nenhum ID ou versão nova.

Feature opt-in `qa-golem-repair`, raiz T autenticada via política existente, pasta `qa-reparo-golem`, seed 910123, Overworld, marcadores explícitos, arquivo nativo real; falha fechada em demais perfis. A bancada App usa somente diretório temporário com drop guard, jamais mundos pessoais. Feature-off compila normalmente. Nenhum pacote ou integração normal autorizados.
