# Nuvens do dragão: referência Java 1.21.1

Base: manifesto oficial do lançador, servidor SHA-1 `59353fb40c36d304f2035d51e7d6e6baa98dc05c`, mapeamentos `03f8985492bda0afc0898465341eb0acef35f570`. Foram conferidos os dois artefatos por hash. A inspeção das chamadas, parâmetros e condições no binário original é uma referência estática, não um teste visual ou uma simulação Java. Nenhum código, mapeamento, som ou textura do Minecraft faz parte deste patch.

| Propriedade | Bola aérea | Sopro pousado |
| --- | --- | --- |
| Raio ao nascer | 3 blocos | 5 blocos |
| Raio por tick ativo | +4/600 | 0 |
| Duração interna após espera | 600 ticks | 200 ticks, limitada pelo fim da fase |
| Origem | Impacto; pode centralizar em entidade viva num raio estrito de 4 blocos | Na direção da cabeça, ancorada no chão |
| Dano nominal por aplicação, sem modificadores | 6 | 3 |
| Dano/impulso direto no impacto | Nenhum | Não é projétil |

Em ambos: espera de 20 ticks, consulta de aplicação a cada 5, repetição por vítima após 20; altura lógica de 0,5 bloco. A fase de chama pousada dura 200 ticks, cria nuvem no tick 10 e remove sua nuvem no fim da fase. Frasco procura uma nuvem de dono dragão que interseccione a caixa do jogador expandida em 2 blocos, não o raio da câmera; reduz 0,5 do raio. No Sobrevivência deve consumir um frasco e manter o restante da pilha; no Criativo a regra de inventário é diferente.

Este commit é o núcleo, sem ligar os emissores ao jogo. Para fechar antes de empacotar:

1. Separar o impacto aéreo do dano direto de Blaze/Ghast; provar parede, chão e jogador/entidade.
2. Ligar sopro pousado a um estado de chama com temporização própria. Preservar os testes de espada e defesa a flechas.
3. Conectar dano, partículas, frasco e escopo de dimensão; não criar sopro fora do End nem permitir coleta de nuvem de poção.
4. Provar no aplicativo as duas origens e o frasco único/empilhado/cheio. Nas cenas visuais, um único ZIP após os dois emissores.

Fontes oficiais de contexto: [Minecraft 1.21.1](https://www.minecraft.net/en-us/article/minecraft-java-edition-1-21-1), [Dragon’s Breath](https://www.minecraft.net/en-us/article/dragon-s-breath).
