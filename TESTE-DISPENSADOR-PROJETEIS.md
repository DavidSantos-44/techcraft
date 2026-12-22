# Dispensador: projéteis reais — candidato QA

Base 2e1dbb7 (destinatários QA). Sem nova versão de save, IDs, arte embutida
ou pacote. Não modifica a prévia geral. Escopo: flecha, ovo e bola de neve,
distinguidos do ejetor (que continua entregando itens).

Critérios de pronto: seis orientações físicas para cada tipo, nascimento
em frente à face, uma munição por borda de subida após quatro ticks;
power sustentado não repete. Primeiro contato (bloco antes de alvo em
empate); flecha do dispensador pode atingir jogador e mob, sem dono
criativo, XP/crédito de jogador ou dano escalado pela dificuldade de
hostis; flecha recuperável após impacto em bloco usando o sistema já
existente. Ovo causa deslocamento sem dano em mob e reutiliza sorteio
de 0/1/4 pintinhos uma vez. Bola de neve causa três HP ao Blaze e zero
aos demais mobs, com deslocamento. Ovo e neve param ao atingir jogador,
sem causar dano; cristal e moldura encaminham ao comportamento de
impacto já existente sem dono criativo. As trajetórias do arco e ovo do
jogador e flecha de esqueleto preservam seus caminhos anteriores.

Teste App usa o mesmo tick de projéteis da produção: espera três ticks
sem lançamento, quarto dispara, sinal mantido não repete, recupera
uma flecha, salva segunda pendência e reabre, dano em jogador em
Peaceful, morte de mob sem XP, ovo com sorteio e sem duplicação, neve
em Blaze e mob comum, ejetor deixa munição como item, salva depois de
impactos e reabre sem novo disparo ou drops duplicados. Teste independente
valida 288 lançamentos, seis faces, colisão prioritária e evento terminal.

Limites: o tipo Snowball não existia no motor; foi implementado para
dispensador via solver compartilhado, não a ação de lançar da mão do
jogador. Velocidade, dispersão, arrasto e impulso numérico são candidatos
de calibração; campos privados de Java 1.21.1 não foram inspecionados.
Sem declaração de bit a bit da física. A base não salva projéteis em voo
nem mantém flechas cravadas como entidades (usa drop recolhível ao atingir
bloco); este trabalho preserva pendência antes do disparo e drops após
impacto, não promete persistir o voo. O teto existente de 64 projéteis
continua; não consome se o teto já está cheio. Atribuição ambiental do
loot/XP explicitamente separada, IA de aggro do mob ainda usa rotina
existente. Visão/efeitos do Acer e casos de escudo/cinemática carecem de
validação no Java instalado. Demais ações especiais do dispensador
permanecem fora deste escopo.

Referências primárias:
- [Mojang Dispenser](https://www.minecraft.net/en-us/article/block-week-dispenser)
- [Mojang Dropper](https://www.minecraft.net/en-us/article/block-week--dropper)
- [Mojang Egg](https://www.minecraft.net/en-us/article/taking-inventory--egg)
- [Mojang Snowball](https://www.minecraft.net/en-us/article/taking-inventory--snowball)
  (confirma exatamente 1,5 corações no Blaze, sem dano aos demais).
- [Yarn 1.21.1 ProjectileItem](https://maven.fabricmc.net/docs/yarn-1.21.1%2Bbuild.3/net/minecraft/item/ProjectileItem.html)
  e [EggEntity](https://maven.fabricmc.net/docs/yarn-1.21.1%2Bbuild.3/net/minecraft/entity/projectile/thrown/EggEntity.html);
  interface pública, não código proprietário.
