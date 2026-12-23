# QA aranha das cavernas (Java 1.21.1)
Arena descartável, sem spawn natural/spawner automático, sem alterar saves pessoais. Evidência: JAR e mappings oficiais 1.21.1 validados com SHA-1 do manifesto.
* 12 HP, hitbox 0,7×0,5, olho 0,45, modelo da aranha em escala 0,7 (renderer original). Reuso da malha e som da aranha; sheet `entity/spider/cave_spider` local, sem arte distribuída.
* Picada bem-sucedida aplica veneno I por 7 s (Normal) ou 15 s (Difícil), nada em Fácil/Pacífico ou escudo/dano não aplicado. Imune a veneno, não a regeneração.
* Loot local vanilla: linha 0–2, olho de aranha só por abate do jogador (1/3 sem Saque); fallback não soma loot local.
* Save V104 opcional mantém criatura e efeitos; V103/V100/V95 internos iguais e remove camada quando não há espécimes.
* Limites: subida por colisão horizontal, limites referenciais ±3 e impulso vertical 4 blocos/s usando física existente; sem equivalência da trajetória inteira Java, sem teia física/spawner natural, sem caminho de IA completo. Mantém navegação do sistema existente.
* Gerador: `cargo run --locked --example dot_qa_cave_spiders -- pasta-nova`. Compare a picada em Fácil/Normal/Difícil e reabra mundo; não distribui material da instalação original.
