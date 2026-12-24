# Minecart no dispensador — QA assinada, não jogo comum

Base df91296a, feature qa-minecart-dispenser OFF. Apenas carrinho de
passageiro comum, ItemStack canônico exato; nome, encantamento, desgaste
ou qualquer componente diferente é recusado antes de débito. Sem ID,
registro ou versão DVXL nova. CRT1 continua sendo a fonte do veículo.

Auditoria factual em memória do servidor Java 1.21.1 oficial (SHA1
59353fb40c36d304f2035d51e7d6e6baa98dc05c, mappings SHA1
03f8985492bda0afc0898465341eb0acef35f570; nenhum JAR/asset/código
retido). MinecartItem$1.execute: eixo X/Z do centro da fonte deslocado
por step×1.125; Y é floor(centerY)+stepY (não multiplicar por1.125),
mais correção de trilho 0.1 plano/0.6 ascendente. Quando frente é ar e
há trilho abaixo, −0.9 plano (ou direção DOWN), −0.4 ascendente sem
DOWN. Sem trilho e condição de ar, default fallback. Criação recebe
ItemStack e chama addFreshEntity, depois shrink1. O recorte conserva
item antes da criação quando o carrier não representa componentes.
Fonte primária corroborante para os estados: NeoForge 1.21.1
MinecartItem.java.patch hunks33/49:
https://github.com/neoforged/NeoForge/blob/1.21.1/patches/net/minecraft/world/item/MinecartItem.java.patch

No App, MINECART passa pela transação de máquina existente, não pela
lista genérica. T autenticado + markers dedicados + path canônico da
cena/seed; root/test override somente cfg(test). Fora do domínio
continua recusado (não altera dropper, creative, use_cart). Fallback
só nas combinações vanilla conhecidas; preserva pilha e posição de
ejeção existentes, respeita limite de drops. Falha de geometria,
capacidade, entidade na frente/hull, residência ou rail
ambíguo recusa sem trocar para fallback. Usa CartFleet com posição
exata e a orientação incumbente do trilho, verifica se o solver
existente reacquire a mesma faixa após carregar CRT1; não teleporta
para meio do trilho. Mantém a colisão local conservadora e exceção
existente para suporte de rampa, checa seco. Não afirma que Java
recusaria todos os casos de colisão (addFreshEntity vanilla não
equivale ao teste do motor local), nem paridade de yaw/movimento.
Estados inclinados/perpendiculares cuja posição não cabe no solver
continuam recusados, mesmo se fórmula exata conhecida. QA limitado
a |x,z|<=4096 e Y internos, não world border vanilla.

Prova planejada: cálculos seis faces, rail frontal plano/ascendente,
inferior plano/ascendente, fallback e chunk desconhecido; App real
pulso4 ticks, cada face, ocupação recusada, marcador ausente,
metadado recusado, fallback, save com pulso pendente e duas
reaberturas, registro exato. Não inclui assets originais/visitante,
pacote, main, release ou atualização.
