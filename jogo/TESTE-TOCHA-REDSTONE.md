# Tocha de redstone de chão

No mundo descartável **QA Tocha de redstone de chao**, a tocha e a lâmpada começam acesas. A alavanca está à direita, e o repetidor aponta para o bloco de pedra sob a tocha.

1. Ligue a alavanca. Depois do atraso curto, a tocha e a lâmpada apagam.
2. Desligue a alavanca. Ambas reacendem. Salve e reabra sem mexer na alavanca: o circuito mantém o resultado.
3. Com a tocha acesa, quebre o bloco de pedra que a sustenta. A tocha cai uma vez como item em Sobrevivência e a lâmpada apaga.

O ensaio automatizado verifica 2 ticks de atraso da tocha após o sinal chegar ao apoio, saída 15 sem energizar o próprio apoio e propagação forte pelo cubo acima. A bancada também cruza um limite de chunk. Referência: Minecraft Java 1.21.1, binário e mapeamentos oficiais da Mojang (`RedstoneTorchBlock`). A lógica usa o mesmo circuito e luz do TechCraft. Tocha de parede, burnout e salvamento da fase exata de um timer pendente não entram nesta versão.
