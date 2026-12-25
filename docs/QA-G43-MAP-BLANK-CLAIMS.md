# G43 MCQ1 estoque de mapas vazios — QA interno

Base exata `730ada3bb0988e3e437aa0b440a8127c43f137b8` (App MCQ1).
Não registra IDs, mudanças em normal, pacote ou launcher. Mantém
`cfg(all(test,feature="qa-cartography-item-carrier"))`.

O estoque sem MapId precisa sobreviver ao save para permitir um futuro
uso jogável, sem transformar mapa vazio em treasure_map ou placeholder.
Somente a sala descartável App (seed434302, marcadores e source hash)
aceita uma claim com payload explícito `[0,0,0,0]` e contagem1–64.
O item permanece um stack vazio canônico, não consome nem aloca MapId.
Tag4 continua no formato exato anterior, Technical continua a recusar
blank, e DVXL interno segue sem qualquer ID privado. A mudança é uma
extensão do contrato de teste MCQ1, não versão de produção. Leitores App
anteriores não aceitam o novo tag0; envelopes anteriores com somente
mapas preenchidos continuam válidos, sem mudar seu encoding. Não existe
migração de save real. Recusa raw filled sem componente, pane de
fixture, blank nomeado, contagem fora do limite, local não suportado,
tag0 com bytes não nulos e destino ocupado.

Teste App real headless: estoque8 transferido ao baú por UI, Q drop de
mapa vazio, estoque2/baú8/drop1 preservados, offhand3 preservado no
terceiro reopen. Uso posterior de 1 blank cria um só ID novo, não altera
estoque restante e preserva os mapas anteriores. Gate CRC/SHA-correct
recusa oito casos malformados; teste Technical de19 corrupções,
feature-off e benchmarks agrupados permanecem.

O Acer ainda não está acessível; o único catálogo exercitado é
sintético. Não há prova visual de mão, raster, atlas GPU ou launcher
D. A futura sala runtime exigirá preflight no próprio JAR local
1.21.1, IDs de scope sem colisões e representação real de sprites
e mapa em mão, sem distribuir conteúdo do cliente.
