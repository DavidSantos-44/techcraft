# Ovelhas coloridas (candidato separado)

Base Geral15: a7730a06996b2a5df5142e63b9c897343cb79450.

Critério: 16 corantes existentes, uma unidade por mudança válida em Survival,
nenhuma em Creative, nenhum consumo se a cor coincide ou o animal está tosquiado,
mesma lã após crescer e após reabrir o save, e lã da mesma cor ao morrer. A folha
de lã da ovelha é reutilizada e multiplicada pela paleta; pele, UVs, geometria e
iluminação preservadas. Nenhum asset de terceiros foi adicionado.

FAR3 é emitido somente quando existe ovelha com lã não branca. Usa o tag de
espécie (3 bits), variante (4 bits), flag tosquiada (1 bit), mantendo os 33 bytes
por registro. FAR1/FAR2 continuam com o mesmo layout; LAY1 continua independente.
DVXL v58 usa sufixo de 8 bytes com versão interna e SCF3, coberto pelo CRC. As
versões 56/57 ficam reservadas para abelhas; eventual integração deve desempilhar
v58 antes de 57/56, e rejeitar v58 em versões interiores.

Mojang documenta diretamente o cruzamento vermelho + amarelo = laranja:
https://www.minecraft.net/en-us/article/craft-colourfully-dyes
A candidata usa as receitas de dois corantes existentes, herda cor de pais
idênticos e escolhe um dos pais quando não há receita. Não confirma a sequência
de RNG ou todos os cruzamentos da versão Java 1.21.1. Não mudar a população natural
até confirmar a distribuição dessa versão. A cor visual reutiliza a paleta atual
e precisa da tela de David para comparar o efeito sobre o arquivo local Java.

Nenhum merge/publicação. Herança candidata mantida nesta branch enquanto falta
auditoria fiel de Java 1.21.1. O atualizador não muda.

## Cena Geral16

`cargo run --locked --example dot_qa_ovelhas_cores -- <pasta-nova>` prepara
`mundos/qa-ovelhas-e-cores`. Abre em Survival já diante da ovelha branca,
com corante azul no primeiro slot, tesoura no segundo e trigo no terceiro.
Atrás do portão interno estão uma ovelha vermelha e uma amarela; os 16
corantes estão disponíveis no inventário. A entrada permanece dentro da
cerca; a cena não lê nem copia mundos pessoais.

Checklist único: tingir a branca de azul, tosquiar e cruzar a vermelha com
a amarela para obter cria laranja; salvar e verificar as cores ao reabrir.
