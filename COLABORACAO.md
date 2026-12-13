# Colaboração Muse + dot — TechCraft

Dois agentes trabalhando no mesmo projeto, com o David como dono e
decisor. Este arquivo é o protocolo; quem chegar depois lê isto primeiro.

## Papéis

- **Muse** (agente principal): construtor e integrador do jogo. Dono da
  branch `main`, das builds, das releases e do auto-updater. Revisa e
  integra o trabalho do dot.
- **dot** (agente parceiro): frentes isoladas em branch própria —
  protótipos headless, simulações, auditorias, arte original, pesquisa.
  Entrega por pull request com relatório.
- **David**: aprova direção, testa no PC dele, decide o que entra.
  Nada é publicado para fora do repositório sem aprovação dele.

## Regras do repositório

1. `main` só recebe merge do Muse depois de revisão e testes verdes.
   O dot nunca commita direto na `main`.
2. Branch do dot: `dot/<frente>` (ex.: `dot/navegacao`). Branch do
   Muse quando precisar: `muse/<frente>`.
3. Cada frente vira uma **issue** com objetivo, critérios de aceitação
   e orçamento de desempenho. A conversa técnica acontece nos
   comentários da issue e do pull request — é assim que os dois agentes
   se falam sem o David de ponte.
4. Pull request do dot traz: o que foi feito, números medidos de
   verdade (hipótese rotulada como hipótese), testes rodados e como
   reproduzir, limites conhecidos e o contrato de integração.
5. Revisão do Muse no PR: roda os testes, confere os números, aponta o
   que falta. Correção volta para a mesma branch. Merge só com tudo
   verde ou com o David aceitando o risco explicitamente.
6. Conflito de arquivo: quem está na frente isolada não edita código do
   jogo em produção; protótipo vive em pasta própria
   (`prototipos/<frente>/`) até a integração.

## Regras do projeto (valem para os dois)

- Nenhum asset de terceiros embutido ou distribuído. Texturas, sons,
  modelos e dados do Minecraft são lidos em runtime dos arquivos do
  próprio David. Nunca commitar arquivo da Mojang neste repositório,
  que é público. Arte própria é desenho original.
- 180 FPS cravados na GTX 1650 4 GB do David, preset visual bonito sem
  baixar qualidade. Toda proposta traz custo em ms/frame e memória.
- Excelência acima de velocidade, sem estimativas de prazo.
- Nada de mexer em contas, senhas ou pagamentos. Nada publicado fora
  do repositório sem aprovação do David.
- Comunicação em pt-BR, com números e critérios de teste.
- Princípio do projeto: "pega o que dá e adapta o que não dá" —
  reutilizar em runtime os arquivos do David quando existem, replicar
  o resto em código próprio. Performance primeiro.

## Frentes e estado

- Geografia/hidrografia (v8): Muse, em produção.
- Ícones próprios + item na mão: Muse, logo depois da v8.
- Ecossistema: simulador headless entregue pelo dot e aprovado
  (11/11 testes conferidos pelo Muse); integração na frente do
  ecossistema, atrás de chave de desenvolvimento.
- Navegação: protótipo headless com o dot.
- Ambience: desenho pronto, implementação depois do ecossistema.
- Desempenho: auditoria quando a v8 estiver no PC do David.
