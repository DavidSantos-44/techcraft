# Oráculo Java 1.21.1: vetores de correnteza
Execute o probe com um JDK 21 e arquivos oficiais, numa pasta descartável
separada do jogo. Nenhum binário, classe ou recurso de terceiros é
distribuído com o TechCraft. O fonte desta pasta é apenas a bancada de
comparação do TechCraft, não código de implementação da Mojang.

- SHA-1 do cliente Java 1.21.1: `30c73b1c5da787909b2f73340419fdf13b9def88`.
- SHA-1 do mapeamento oficial: `2244b6f072256667bcd9a73df124d6c58de77992`.
- O classpath precisa do JAR cliente e suas bibliotecas oficiais de versão.
- Comando (Linux): `java -cp 'client.jar:libs/*' WaterOracle.java`.
- A bancada inicializa registro, usa uma grade sintética de blocos em memória
  e observa `FluidState.getFlow` via reflexão. Não edita a instalação ou saves.
- O teste Rust usa os nove vetores medidos. Isso verifica direção do fluido,
  não paridade completa da trajetória da entidade: o integrador Rust usa
  acoplamento por velocidade, e os rios gerados mantêm metadados próprios.
- O caso lateral usa cubos cheios, ar e fluido; faces de blocos parciais
  e waterlogging não fazem parte da comparação.
