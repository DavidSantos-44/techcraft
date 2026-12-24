# Cidade procedural do End: readaptação QA
Base: integração Muse/Astra; preserva seu algoritmo de células, torres, ponte, navio, chests e shulkers. O gerador normal da etapa G25 e o perfil de moldes Java local continuam separados.

Problema observado: no snapshot Muse eee5732, os oito pedestais legados continuam carimbados/entregando recompensa, enquanto os navios novos também registram élitros nas molduras; chunks antigos regenerados poderiam modificar a progressão sem consentimento. A tabela local do catálogo deve permanecer a única fonte para tesouros normais: uma aproximação ao abrir uma chest registrada não é a tabela vanilla.

Correção candidata: `prepare_native_end_qa` fica disponível somente como preparação explícita QA, nunca no streaming comum. Preenche o conjunto exato de chunks da geometria e os oito centros antigos, sem pedestais legados, marca esses chunks editados e os oito centros como resolvidos na estrutura existente; instala marcadores de moldura/tesouro/sentinela uma vez através das estruturas existentes. O save normal armazena os chunks e tombstones, sem ID nem versão nova. Se um marcador não puder ser instalado ou houver baú legado, não devolve uma cena parcial.

Teste: quatro seeds reproduzem a geometria original, determinismo dos marcadores, apoio, gateway e sentinelas; seed42 prepara todos os chunks e reabre duas vezes após colher um élitro e uma recompensa sintética (teste de transação, não loot vanilla), tenta criar baú nos oito centros sem receber recompensa adicional. Mundo comum mantém um baú legado e nenhum marcador novo. Não acessa nem distribui assets/código do Minecraft.

Limite: esta cena é uma bancada para verificar conservação/forma; não promete geração natural fiel, frequência de navios, rota de progressão ou FPS no Acer. Não ativar em mundo comum, não publicar versão, não subverter perfil autenticado de navio do catálogo. A tela do David continua necessária para aprovar o visual.
