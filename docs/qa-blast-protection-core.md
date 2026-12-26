# Proteção contra explosão — núcleo tipado de equipamento
Referência oficial Java 1.21.1 (servidor SHA-1
59353fb40c36d304f2035d51e7d6e6baa98dc05c, mapeamentos
03f8985492bda0afc0898465341eb0acef35f570, ZIP externo/interno sem áudio,
temporários removidos). Dados factuais verificados: nível máximo IV,
peso 2, bigorna 4, custo min 5 e max 13 mais 8 por nível acima do I.
Grupo exclusivo armor contém proteção geral, contra explosão, fogo e
projéteis. Efeito soma 2 pontos por nível somente para tipo de explosão
sem bypass de invulnerabilidade. O outro efeito soma 0,15 por nível
em resistência de knockback de explosão; modificadores geram IDs
distintos por slot, quantidade linear f32 convertida para f64; o
atributo registrado limita de 0 a 1. A redução por pontos depois das
reduções prévias usa clamp0..20 e divisão por 25.

O formato histórico de encantamentos ocupa os 32 bits com as features
existentes; inserir mais um nibble corromperia outros encantamentos.
Este núcleo usa somente o contêiner tipado experimental de quatro bytes
(tag 4 isolada, sem ativar registro/menu/arquivo normal) e valida a
peça real, slot, nível e incompatibilidade. Subconjunto explícito de
peças humanoides suportadas, sem mistura com outros componentes ou
enfeites nesta prova. Não afirma paridade da aquisição, tabelas completas,
múltiplos componentes, bigorna, gravação normal ou desgaste. persistable_stack
continua recusando portador tipado fora da fase dedicada. Nenhum asset
ou dado de terceiros incluído.
