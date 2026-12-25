# G43 cartografia — reconciliação e primeiro App técnico

Base comum `bade8be3f19ac76d0ec563f15c4e5363ef3bc203`; deltas exatos, ambos OS verdes antes da reconciliação:
- paleta `96bf1e4bc6b6e0d6e83d7c0ebc4aa90692dc97fb`, árvore fc541c13a1a9785f49da2356d72d5fa39fa6ecbb;
- MCQ1 `429f80cff23cdd917f2ee2244715536bf1f58c01`, árvore 9e99d13baadf2e7f3d51135b4fa32ecb6ee873db;
- catálogo `9a6b1354bba66f49372da1d15a523f904e35a866`, árvore e7f022baaca356581d45d1bd6b9ee1b9ca98d87f;
- guard de importação `bafe0438d036313e29510dcb153af93a045d2464`, árvore 41317af134c541995b6b49f14a57c317e0b89c93.

## O que este passo testa

Somente `cfg(test, qa-cartography-item-carrier)` no App render. Fixture com seed específica, três blocos testemunha, root e mundo canônicos, um único mundo, SHA do DVXL inicial, JAR sintético local, App sem gfx. Não é executável jogável, scope de distribuição nem assinatura de manifestos G42. Exclui C/R/L/perf/Astra. Registry temporário contém apenas IDs de mapa 65000–65002 já exclusivos dos testes; nenhuma alteração do registro comum.

O clique direito real do App chama o adapter de mapa vazio no ar, apenas mão principal ou secundária quando a principal está vazia. Não altera prioridade real de interação com blocos/entidades. Uso contínuo sem clique, mapa preenchido, marcador alterado e mira em bloco são recusados. Cria identidades MapStore independentes, mantém RGBA inicial em branco, prova amostra de terreno explícita e fluxo de inventário nativo. Mapa excedente vira Drop vivo real. Não ativa cadence de atualização Java, som, stat, tint ou renderer especial. Save pelas duas entradas do App, troca/reabertura de mundo, criação e mudança de dimensão ficam recusados sem alterar os bytes antigos.

## IDs e gates futuros

- Varredura do código dessa base: literais ItemId >=3700 ativos ou privados conhecidos: 3700 (C), 3800 (L), 4100/4101 (R); 65000–65002 somente fixture. Blocos L 3800–4055 e sentinela 4095 não são IDs de mapa. 4200–4202 não aparecem como ItemId/BlockId nem bases/finais dos intervalos atuais e o registro ordinário não os registra. **Não foram reservados**, não são IDs ativos, nem foi feita prova de todos os perfis dinâmicos/branches concorrentes. Probe não autoriza registro.
- Mapa do tesouro legado 1809 continua estático, separado do futuro mapa real; painel de vidro físico ainda ausente.
- Antes de reservar IDs por decisão coordenada, repetir auditoria do registro efetivo N/T/R/L/C e dos deltas concorrentes, verificar catálogo do JAR real 1.21.1 lido localmente, modelo/PNG/tint e capacidade do atlas completo. Nenhum asset Java foi baixado ou incorporado.
- Somente depois: criar perfil dedicado de executável e hash próprio (nenhuma letra/capability agora reservada), binding imutável de root/seed/JAR, mundo descartável e marcadores; o registro, receita e eventos devem existir exclusivamente nesse perfil. Mudança de mundo e escopos mistos recusados.
- MCQ1 atual é test-only e não é formato de produção. Runtime futuro precisa substituir o filtro conservador de bytes por validação estrutural e registry real; provar todas as claims persistidas atomicamente, transferências/contêineres/itens no chão, cross-dimension, rollback e compatibilidade DVXL. Até então, não abrir uma sala jogável que possa perder mapas ao salvar.
- A renderização real do mapa na mão exige fundo/raster em resolução original e o caminho especial do renderer Java comprovado no JAR/cliente autorizado. A geometria genérica destacada pelo catálogo não substitui isso. Sem aprovação de produção ou pacote nesse passo.
