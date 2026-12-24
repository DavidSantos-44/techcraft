# Fruta do coro — cooldown e amostragem de teleporte Java 1.21.1

Referência oficial cliente Java 1.21.1, SHA-1
30c73b1c5da787909b2f73340419fdf13b9def88, auditado em memória
com permissão da ferramenta: método de consumo de ChorusFruitItem
possui até 16 tentativas; X/Z por nextDouble com offset
(r - 0,5) × 16; Y por nextInt(16) − 8; cooldown do item de 20 ticks.
Nenhum JAR, bytecode ou asset retido. Artigo oficial
https://www.minecraft.net/en-us/article/taking-inventory--chorus-fruit
descreve consumo e teleporte aleatório próximo.

O TechCraft antes usava 24 tentativas, posições inteiras ±8 e
altura ±4, sem cooldown. Alteração preserva busca do primeiro
apoio, rejeição de água, portal, cerca/colisão, mundo vazio e
chunks frios, sem carregar chunk. X/Z contínuos e Y 16 valores;
se o corpo cruzar borda de coluna, verifica todas as células
residentes e não fluidas antes de pousar. O RNG hash próprio
não é alegado como sequência idêntica à Java.

Cooldown iniciado ao concluir 32 ticks, mesmo se nenhum destino
for válido. Bloqueia tipo coro em qualquer slot/Creative, não
outros alimentos; cancelar ou trocar de slot não zera. Relógio
20 ticks com acumulação fracionária; sessão nova reseta sem
save novo. Mantém a regra atual de re-clique para outro consumo,
não muda geração, chefe, mundo, regras de suporte existentes
ou animação/arte. Overlay visual de cooldown não implementado
nesta frente; prova é de comportamento.

Gates:
- core cooldown 20 ticks, slots compartilhados, cancelamento,
  outro alimento, Creative sem consumo, passos fracionários;
- core 16 tentativas e parada na quarta, 4.096 amostras,
  16 offsets verticais, coordenadas contínuas, pouso e vetos;
- App real com mundo vazio: consumo sem teleporte, troca de slot
  durante cooldown, segunda ação apenas após 20 ticks, sem carregar
  novo chunk; regressão App de pouso, Creative e vazio preexistente.
