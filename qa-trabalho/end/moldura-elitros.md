# Moldura do navio do End

O marcador local Elytra criado no porão agora instancia uma entidade fina apoiada na parede, sem ocupar a célula. Rotação da peça mantém a frente da moldura e o bloco de apoio juntos. Um ataque que enxerga a face libera um élitro. A moldura vazia não libera outro. Perda do apoio em edição explícita deixa um registro de remoção, de modo que o loot não reapareça após hidratar o marcador. Um chunk não residente não é interpretado como apoio quebrado.

A seção FRM1 do save v30 é opcional para mundos sem molduras. Salva estado cheio, vazio ou removido por posição e direção, inclusive no End inativo. Não muda saves antigos que não têm o recurso. Mantém compatibilidade de leitura das versões anteriores. Sem usar caixa ou outro bloco no lugar da entidade, e sem duplicar o drop persistido.

É parte da bancada do navio; não habilita cidade/loot em saves normais. Ainda não inclui colocação manual, rotação de item, obter a moldura vazia como item, projétil, outros itens nem efeitos de dano gerais. Referência dos moldes: instalação Java 1.21.1 do jogador. Nos testes e no gate sintético nenhum arquivo da Mojang é embutido.
