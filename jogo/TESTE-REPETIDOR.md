# QA Repetidor de redstone

Abra só o mundo descartável **QA Repetidor de redstone** nesta versão de prévia; não carregue o mundo de teste em builds anteriores. O save preserva o bloco, atraso, orientação e saída; o tempo restante de transições em andamento é reavaliado quando o chunk volta em vez de ser gravado.

1. Ligue a alavanca da linha à esquerda. A lâmpada à direita liga depois do atraso 4 (0,4 s a 20 game ticks/s).
2. Ligue a alavanca atrás do repetidor central. O repetidor lateral passa a apontar sinal nele; aparece a barra preta de trava. Desligue a alavanca da esquerda: a lâmpada deve ficar acesa.
3. Desligue a alavanca de trás. O centro destrava e a lâmpada apaga após o atraso selecionado.
4. Clique com o botão direito no repetidor central: o atraso passa de 4 para 1 e a tocha móvel muda de posição. Teste a diferença religando a alavanca da esquerda. A bancada tem ingredientes nos slots 2–4 (tocha/pó/tocha sobre três pedras). Quebrar o repetidor restitui um item.

Referências primárias: [receita dos exemplos oficiais Mojang](https://github.com/Mojang/bedrock-samples/blob/main/behavior_pack/recipes/repeater.json) e [artigo da alavanca e orientação do sinal](https://www.minecraft.net/en-us/article/taking-inventory--lever). Os testes do TechCraft não equivalem a um confronto de ordem de atualização no Java. A prévia não introduz energização forte/fraca pelos sólidos, comparadores, regras direcionais complexas do pó ou persistência do prazo de pulsos.
