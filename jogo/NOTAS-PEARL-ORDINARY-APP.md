# Pérola precisa (App ordinary, atrás de feature de validação)

A coleção PON1 tem agora candidato para entrada real e consumo, cooldown de
20 ticks, movimento fracionado em 20 Hz, billboard da pérola, dano de queda
bruto 5 e origem do endermite antes de teletransportar. Salvar durante voo
preserva corpo, fração e identidade; morte limpa corpos sem reutilizar IDs.
O sorteio independente é reprodutível por seed/dimensão/ID, não replica o
estado de RNG do Java. Os espaços de QA de pérola assinada são independentes.

O probe usa jogo ordinário descartável e seed com sorteio positivo comprovável,
não substitui o RNG em produção. O dano protege armadura base e usa efeitos
e Protection já presentes. Janela compartilhada com outras fontes, Feather
Falling, interação com quadro/pintura, tickets de chunk e transferência de
proprietário entre dimensões ainda precisam de provas nativas. Gateway move
apenas a pérola ao destino fornecido pelo sistema da dimensão; se não houver
destino confirmado mantém a fila. A API de gateway e contato especial deve
ser testada em conjunto antes de promover. A feature NÃO está em main-consolidada.

Nenhum asset distribuído. Não há alteração no caminho normal feature-off.


## Contatos com moldura e pintura
Auditoria factual do servidor Java 1.21.1 verificado SHA-1
59353fb40c36d304f2035d51e7d6e6baa98dc05c, mappings
03f8985492bda0afc0898465341eb0acef35f570, servidor e jar interno sem áudio,
arquivos temporários removidos. A pérola usa fonte arremessada com zero
de dano, ignorando o retorno de hurt; na moldura comum não fixa e não
invulnerável, contato não explosivo com conteúdo ejeta só o conteúdo.
Moldura vazia e pintura seguem o dano de entidades presas ao bloco,
que remove a entidade sem depender do valor de dano. Criativo suprime
drop comum; no Java também existem fixed, drop chance e doEntityDrops,
ainda sem adaptação completa no TechCraft. A proteção de colônia única
do inventário existente não foi removida.

Port usa transação real de moldura/pintura, revalida contato atual e
recibo antes de mudar alvo, conserva o voo quando outra mudança invalidou
o token. Não há afirmação de paridade para alvos não representados no
carrier, quadros fixed/NBT, dano zero a outros mobs, ou limitação de
tickets entre dimensões. Novo processo verifica contato real na
moldura ocupada/vazia e pintura, três drops exatos e criativo sem
drop adicional, save/reopen. Feature opt-in permanece.


## Tickets de colisão e gateway (novo candidato)
Apenas 32 coordenadas distintas (2 por corpo no máximo) podem solicitar
presença para pérola ordinária, no orçamento normal de geração e de
inserção, no máximo 2 novos pedidos por frame. Não criam atividade de
malha ou spawn comum fora do raio, liberam chunk gerado não editado e
cancelam trabalho abandonado. Chunk editado permanece intacto. A
coleção solicita a célula atual e primeira fronteira ausente; nenhuma
colisão inventada, a trajetória retoma com dados residentes. Chunks
são fornecidos pelo worker existente, não geração síncrona por frame.
Prova App real distingue chunk remoto residente de ativo/renderizado.
Prova fallback End: gateway move a pérola sozinha, cooldown de 40 ticks,
salvar/reabrir antes do impacto, confirmar um impacto no piso.
Não afirma paridade completa dos tickets Java, do End procedural
local (EJN1), nem transferência de jogador entre dimensões.

## EJN1 End ordinário com catálogo local
Candidato de validação separado: usa o processo EJN1 normal existente,
com catálogo artificial de teste (nenhum JAR do jogador ou asset
redistribuído). O gateway de vitória real transfere só o voo, guarda
as relações do gateway e PON1 dentro do carrier EJN1, reabre com dono
ainda no ponto de origem, solicita chunk de colisão pelo worker se
necessário e confirma impacto único no piso, dano bruto5 e débito.
As provas de moldura do navio/elytra e retorno para Overworld continuam
ativas; controlador legado permanece byte-identical. Sem afirmar
paridade de tickets de outra dimensão, portais Nether, RNG ou
atribuições de dano compartilhado.
