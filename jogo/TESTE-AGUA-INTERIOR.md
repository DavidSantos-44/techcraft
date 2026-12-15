# Água derivada ao reabrir um mundo

Abra **QA Recuo interior** e deixe o jogo rodar sem colocar ou tirar
blocos. Os restos da corrente no corredor, sem fonte, devem secar.

Abra **QA Agua alimentada**. A corrente parecida ainda tem sua fonte;
deve continuar molhada. No teste automático, o primeiro caso foi de
9 para 0 voxels e o segundo manteve 10 nos mesmos níveis.

Esses dois mundos são descartáveis. O atualizador fica desligado. A
correção não muda a mecânica do balde ou o formato do save: ela reativa
trabalho de um derivado interior quando o chunk editado volta a ser ativo.
