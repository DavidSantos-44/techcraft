# QA: husk ("zumbi do deserto"), referência Java 1.21.1

Arena isolada, sem spawn natural e sem alterar worlds pessoais.
Referência oficial: cliente e client mappings 1.21.1 verificados pelos hashes SHA-1 do manifesto Mojang; dados e modelos não distribuídos.

- Adulto: 0,6 × 1,95, olho 1,74; 20 pontos base, não queima ao sol; malha zumbi com escala relativa do renderer 1,0625 e folha original `entity/zombie/husk` apenas local.
- Conversão: contador Java 0 inicial, −1 ao sair d'água; 600 ticks de olhos submersos, depois 301 ticks até <0. Continua em terra depois de iniciar, congelando quando fora de simulação. Cria outro Zombie, sem loot por transformação.
- Ataque desarmado aplica Fome I após dano aceito, por 140 × trunc(dificuldade efetiva) ticks; sem relógio e ocupação regional comprovados não aplica efeito. Teste isolado da duração com contexto Java; a arena comum ainda não mede relógio regional completo.
- Loot de zumbi: carne podre 0–2; raro quando morto pelo jogador 2,5% de ferro/cenoura/batata. Só recursos originais instalados; ambient/hurt/death/converted_to_zombie locais, silêncio se ausentes.
- V103 HSK1 opcional guarda indivíduos, conversão, e zumbi resultante; remove camada quando não há espécimes. V100/V95 internos permanecem idênticos.
- Não afirma paridade de navegação Java, atributos regionais aleatórios, equipamentos/bebês, transformação subsequente de zumbi a drowned ou spawn natural. Brincadeira de teste; sem atualizar principal.

Gerar `cargo run --locked --example dot_qa_husks -- pasta-nova`. No mundo: compare o husk ao zumbi comum; aguarde 45 segundos de olho submerso no tanque, que conclui a transformação; salve e reabra. Sem expectativa de fome na arena até integração de relógio regional.
