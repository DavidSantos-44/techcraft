# Creeper: relógio de fuse no rig aprovado e efeitos locais
O portador nativo usa os dois valores de fuse e a fase fracionária
do relógio global de 20 Hz. Interpolação fonte já auditada: previous
+ partial*(current-previous), dividida por 28. A casca mantém o clamp
visual 0..1 e o rig Brasa aprovado, sem redesenhar suas juntas ou
texturas; retira apenas a segunda suavização de fuse para corpo
nativo, porque o próprio relógio já entrega interpolação e resfriamento.
Corpos legados conservam entrada e relaxamento anteriores. Não declara
paridade de escala/overlay do renderer Java e não muda o modelo aprovado.

O recibo Primed encaminha o efeito de som já existente ao mixer local
uma vez; Terminal só encaminha Explosion após recibo do efeito de jogo
aceito na bancada. Sem buscar música ou efeitos externos. A instalação
local autorizada do usuário, se configurada, segue sendo fonte do
soundpack; a prova é sem dispositivo e usa efeitos procedurais já
existentes. Teste real do contador de eventos/mixer, fase meio tick,
instância do rig real, e ausência de replay após terminal. Sem ativação
normal ou aprovação visual presumida.
