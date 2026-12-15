# Prévia: balde de lava na fornalha

Abra `Iniciar-teste-da-fornalha-lava.cmd` em pasta separada e entre em **QA fornalha com lava**. Você tem um balde, quatro batatas e uma fornalha à frente.

1. Coloque o balde de lava no slot de combustível da fornalha comum. Com entrada vazia ou saída lotada, ele fica cheio.
2. Adicione um item fundível com saída livre. A queima começa e o balde vazio aparece imediatamente no mesmo slot. Pode ser retirado enquanto a fornalha segue acesa.
3. Confira que a primeira batata assa em cerca de 10 s. O ensaio automatizado acompanhou 100 itens em 1.000 s; não é preciso esperar tudo isso na prévia.
4. Salve depois de começar, reabra e confira balde vazio, progresso e fogo restantes. A queima não deve reiniciar nem avançar pelo tempo fora do mundo.
5. Geradores, esteiras, máquinas e formato de save não receberam combustível novo.

[Mojang confirma o uso do balde de lava na fornalha](https://www.minecraft.net/ja-jp/article/taking-inventory-bucket); as [notas de Java 26.3](https://feedback.minecraft.net/hc/en-us/articles/48913133328013-Minecraft-Java-Edition-26-3) registram o provedor de duração exclusivo. Os valores desta implementação foram verificados no TechCraft, não cronometrados na instalação Java.
