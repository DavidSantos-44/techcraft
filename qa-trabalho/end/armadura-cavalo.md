# Armadura de cavalo no jogo-base

Couro, ferro, ouro e diamante equipam por clique secundário no cavalo
domado, sem usar o lugar da sela. Os itens são unitários e não são
armadura do jogador. No Survival só um equip válido consome a unidade.
Cavalo indomado, outro equipamento já presente ou item modificado na
bigorna não consomem nem substituem a armadura.

Proteção de corpo no Java 1.21.1: 3/5/7/11, com resistência adicional
2 no diamante. A rota de golpes do jogo usa mitigação e saúde
fracionária no cavalo equipado; cavalo sem armadura mantém o comportamento
anterior. A morte no Survival solta armadura e sela uma vez. Caixas, loot
de baú incompleto, interface de remover ou colorir, animações e outras
fontes de dano não fazem parte desta frente.

HOR2/v33 só entra com armadura equipada ou saúde fracionária. Lê
HOR1 anterior, e conserva SHK1 e outras seções no mesmo arquivo.
Cada registro tem 27 bytes, incluindo vida f32, categoria e flags.
Os ícones e nomes originais, quando disponíveis, vêm da instalação no
runtime. As placas sobre o modelo do TechCraft são próprias.

Testes: `cargo test --locked --test dot_cavalo`; `cargo test --locked --features render,audio --lib armadura_de_cavalo`.
