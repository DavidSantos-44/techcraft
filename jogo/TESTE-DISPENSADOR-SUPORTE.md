# QA: suporte de armadura pelo dispensador, 1.21.1

Evidência: manifesto oficial Mojang, cliente 1.21.1
SHA-1 `30c73b1c5da787909b2f73340419fdf13b9def88`, mapeamentos
`2244b6f072256667bcd9a73df124d6c58de77992`. Consulta em memória;
nenhum código/asset original é distribuído.

A inscrição de ARMOR_STAND aponta ao comportamento dedicado. Ele usa o
bloco frontal e EntityType.spawn com flags de alinhamento false,false:
X/Z da posição são centro (+0,5), Y é base do bloco, sem deslocamento.
A caixa original mede largura 0,5 e altura 1,975. O consumidor aplica
Direction.toYRot, (data2d & 3)*90. Java yaw N/S/E/W/up/down =
180/0/270/90/270/270 graus. Na convenção local frente -Z, os 16
passos de rotação são 0/8/12/4/12/12, nesta ordem.

O consumidor original aplica também nome e dados personalizados de entidade.
Nosso suporte QA só representa a variante armless sem esses componentes:
apenas a unidade factory comum é transferida a uma entidade. Variantes
com metadados são mantidas. A caixa precisa estar no escopo assinado
existente, residente, seca e livre de colisões locais. A posição não é
corrigida por tentativa; uma sobreposição, inclusive face para baixo
que cruza a própria máquina, é recusada. Java pode criar com sobreposição
nessas flags: o recorte é deliberado até haver solver/estado equivalente,
e não uma alegação de que a recusa é o comportamento vanilla.

A transação reutiliza o mesmo registro e validação de suporte existentes,
sem novos estados de entidade, física, formato de save ou mudança
de controles. O ejetor continua descartando a pilha exata como item.
