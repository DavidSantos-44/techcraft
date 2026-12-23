# Drop plano da flora alimentar

Bagas doces são comida e item colocável no chão; cogumelos
são ingredientes e colocáveis. O caminho legado de drop tratava
essas três espécies como bloco, por `places=Some`, ignorando
o sprite de item na mesma situação em que o bolo/poeira já
usava sprite. Nova exceção restrita reutiliza sprite local
baked (ou camada de drop dedicada quando disponível), com
um quad de cada lado (12 vértices); sem mexer em plantas,
colisão, atlas, IDs, drop count, save ou geração. Bagas
luminosas já tinham `places=None`; são controle positivo.
Teste dos quatro itens e regressão de blocos sem JAR.
O antigo opt-in de 13 camadas fixas ficou obsoleto após novas
camadas; agora exige a presença de 23 IDs de textura obrigatória
e compara com o catálogo real, também aceitando futuras adições.
