# Som do nado: bancadas descartáveis

Abra `Iniciar-teste-do-nado.cmd` na pasta extraída, separada do jogo principal.
Use som de efeitos ligado; não é necessário abrir um mundo seu.

1. Mundo "QA audio nado 1 - piscina".
   - Ande em frente para entrar. Deve dar um splash curto.
   - Segure Control para mergulhar: o som de submergir é separado
     do splash que tocou quando o corpo entrou.
   - Nade para frente e para trás (W/S). Deve ouvir braçadas espaçadas.
     Pare de pressionar: depois dos sons que já começaram, não deve
     continuar a haver braçadas.
   - Segure Espaço para subir. Quando os olhos voltarem para fora
     deve tocar o som de emergir uma vez. Não repita esse som se você
     ficar parado junto à lâmina. A escada de blocos à esquerda sai da água.
2. Mundo "QA audio nado 2 - reabrir submerso".
   - Abra a cena sem pressionar nada. O jogo não deve fingir que você
     acabou de cair ou mergulhar. Depois emerja com Espaço para conferir
     que a saída real ainda toca. Ao abrir outra vez este mundo já
     jogado, ele pode salvar a nova posição. Ele é descartável.

A prévia não inclui sons da Mojang. Ela procura a instalação padrão do Java
no Windows ou usa os próprios efeitos. O `jogo.log` mostra a origem.
Para uma instalação fora da pasta padrão, use `SONS_MINECRAFT` apontando para
a pasta `assets`; para comparar com o som próprio, escolha `off`. O atualizador
está desligado; não copie seus saves.
