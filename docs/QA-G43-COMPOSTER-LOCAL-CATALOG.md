# Compoteira: catálogo local, QA isolado
- Feature desligada por padrão: qa-composter-local-catalog inclui qa-composter-core.
- Lê somente um JAR explicitamente autorizado no computador do jogador, 1.21.1/1.21.8, caminho absoluto canônico, ZIP limitado. Recusa nomes duplicados, divergência do cabeçalho local, CRC incorreto, modelo/camadas ausentes e limite do atlas excedido.
- Resolve os nove estados por propriedade, herança de modelos e faces, texturas 16x16, atlas em cópia append-only; preserva prefixo exatamente. Sem novos IDs, arquivos oficiais incorporados, fallback visual, alteração de mundo normal ou render App.
- Fixture de geometria e arquivo ZIP originais sintéticos, 12 testes locais verdes. O JAR real não esteve disponível; o teste opcional TECHCRAFT_QA_COMPOSTER_LOCAL_JAR exige caminho explícito. Isso não é aprovação visual, integração de estado nem automação de funil.
