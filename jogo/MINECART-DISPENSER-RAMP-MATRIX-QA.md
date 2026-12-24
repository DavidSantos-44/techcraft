# Matriz de formas do carrinho dispensado

Base 2e3c62a. Não há mudança de fonte de produção: esta rodada testa
quais rampa/curva/rail perpendicular **já** passam pelo solver
CartFleet original, sem reduzir tolerância nem inventar física/identidade.
O teste de matriz instala o dispensador real (não substitui sua célula
por trilho), combina 6 faces × 2 ramos de altura × 10 formas. Arranjos
inviáveis pela ocupação da máquina são contados, não fabricados.
Os aceitos mantêm XYZ de lançamento e CRT1 id/yaw e após restore
reproduzem o primeiro passo do motor local; não equivalência da
trajetória Java. Recusas deixam fleet vazio. App assinado cobre
rampa dirigida a leste no rail frontal e inferior, e rail N/S
perpendicular ao disparo leste (recusa sem consumo).

Auditoria factual adicional Java1.21.1 oficial em RAM, SHA1 servidor
59353fb40c36d304f2035d51e7d6e6baa98dc05c e mappings
03f8985492bda0afc0898465341eb0acef35f570. Nenhum JAR, asset, áudio ou
classe persistidos. createMinecart constrói Minecart para rideable,
chama configuração com ItemStack; tick localiza rail por posição e
chama moveAlongTrack; getPos calcula geometria a partir dos endpoints
e alturas (centro 0.5, base 0.0625). Há ajuste de inclinação e
projeção X/Z antes de mover, confirmado pelo trecho vanilla removido
do patch primário NeoForge1.21.1:
https://github.com/neoforged/NeoForge/blob/1.21.1/patches/net/minecraft/world/entity/vehicle/AbstractMinecart.java.patch
(hunks 361,447). Esta auditoria não certifica rotação inicial nem
equivalência da física completa; nomes de método ofuscado requerem
descritor para desambiguar. As curvas TechCraft usam arco quadrante,
não a mesma geometria de segmento dos endpoints Java. O CartFleet
atual reanexa faixa quando o ponto está a até 0.10 da projeção.
Offset perpendicular 0.125 não satisfaz; abrir tolerância global
afetaria também carrinhos comuns reabertos. Inserir lane manualmente
sem registrar o evento pode produzir comportamento diferente após
reabrir CRT1, que não guarda lane nem fase inicial. Uma correção
geral exigiria modelo de movimento/identidade certificado; não
arredondar posição nem inferir origem a partir da coordenada.
