# Automação vanilla cumulativa (QA)
A base `dot/qa-geral17-native26` / dca98c329f24e23a2e20e0d137c12ee50de12a75 preserva 26 envelopes. Esta união preserva os testes isolados das seguintes origens já verificadas no Windows:
- farinha de osso: fa2b7dca5f595432cae7d9553ed3487c7c5978b3
- tesoura + frasco (inclui a base da tesoura): e5aebfa4c1c3efddec58ddc36295a7919c675a33
- 96 itens genéricos: 7e64041de03fca09441968d0174d68e97ec7484e
- armadura de ferro, quatro slots: 46ead9606acd5e47b9cf4ccb33af4bc063dba662
A ordem de dispatch específico precede a lista genérica. A tesoura preserva desgaste, nome e encantamento; cada ação consome uma unidade ou substitui a pilha conforme a transação, sem acionar duas rotas. O teste adicional reúne as cinco rotas em cinco máquinas e um save real, reaberto durante o pulso e depois da ação.
Não altera a frequência do Redstone, o codec, nem o atualizador. Nenhum novo pacote, main, mundo pessoal, assets ou modelo externo está incluído.
Limites: casos de equipamentos sem modelo/ordem de entidade continuam recusados; genéricos somente IDs auditados de Java 1.21.1, não catálogo universal. Qualidade visual e FPS do Acer não são medidas por este gate.
