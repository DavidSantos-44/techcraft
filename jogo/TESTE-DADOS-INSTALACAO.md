# Prévia: dados da instalação Java

1. Extraia o pacote numa pasta separada e abra `Iniciar-teste-dos-dados.cmd`.
2. Entre em **QA Dados do Minecraft**. Abra o inventário e passe o mouse nas
   tábuas, no graveto e no ferro bruto. Use a bancada à frente para juntar duas
   tábuas na vertical: a receita de graveto deve continuar funcionando.
3. No `jogo.log` da prévia, as linhas `dados vanilla:` mostram de onde vieram
   nomes em português, receitas, tags, loot e modelos, além da carga na abertura.

A busca automática só tenta a instalação padrão do Java 1.21.1 para o JAR
e o índice de idioma da mesma pasta padrão do launcher. Não tenta adivinhar
qual modpack usar. Os pacotes locais mantêm prioridade; `DADOS_MINECRAFT`
continua aceitando um caminho explícito ou `off`. Sem instalação compatível
o jogo continua com dados próprios. Não há nenhum arquivo da Mojang no ZIP.
Não use seus saves originais; o atualizador está desligado nesta prévia.
