# S2 e S3, prova de processo real descartável (QA)

O gate G22 guardas (d2ffce7c, 51269979372) comprova coorte regional, cache, restore, cancelamento, guardas App e caminho normal. Esta é uma etapa independente: executáveis de prova explícitos, sem janela, sem instalar o fornecedor no menu ou no jogo. O jogo recusa o env de sessão runtime antes do log. Não altera algoritmo da água nem o mundo comum.

S2: raiz filha real do exe, updater off, nome e marcador canonical com receita/hash. Sem saves existentes. Volátil: Ready inicial, Pending leste, Veto oeste, publicação após prova real, frio idêntico, edição prevalece; abort cancela. S3: feature adicional, marcador externo identifica world ID/seed/recipe/epoch/exe; slot SPR3 (DVXL interno intacto), escrita única via pending sincronizado, reaberturas em dois processos separados recalculam prova. Recusa criação duplicada, identidade diferente com seed igual, marker errado, corrupção e pending interrompido. Confirma fontes removidas, chegada fria e veto. Nada dentro de mundos, sem fallback ou overwrite cooperativo; não é sandbox contra escritor hostil, hardlink ou troca simultânea de arquivos.

Não são provas de menu, janelas, FPS Acer, integração de chunks livres indefinidamente, End/respawn/relight seguro, nem resolução de #77. Não integrar automaticamente na Geral/normal.
