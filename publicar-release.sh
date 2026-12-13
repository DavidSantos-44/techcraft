#!/usr/bin/env bash
# Publica uma release do TechCraft no GitHub (DavidSantos-44/techcraft)
# para o atualizador automático (jogo/src/updater.rs).
#
# Uso:
#   ./publicar-release.sh <exe-novo> <version> <label> [notas...]
#   ex.: ./publicar-release.sh jogo/target/x86_64-pc-windows-gnu/release/jogo-voxel-david.exe 2 v-sons "Sons originais e tela cheia"
#
# O que faz:
#   1. copia o exe como techcraft.exe (nome fixo do asset);
#   2. gera techcraft-manifest.json {version,label,url,sha256,size,notes}
#      com o SHA-256 e o tamanho reais do exe;
#   3. imprime (e, se o `gh` estiver logado e você confirmar, executa)
#      os comandos de criação da release com os DOIS assets.
#
# Regras:
#   - version é inteiro crescente e NUNCA se repete/reusa: o jogo só
#     atualiza para version maior que a dele (nunca downgrade). Antes
#     de publicar, suba CURRENT_VERSION/CURRENT_LABEL em
#     jogo/src/updater.rs para os mesmos valores e recompile.
#   - Só exe + manifesto na release. NUNCA subir textures.zip, sons ou
#     qualquer arquivo do Minecraft do David: o repo é público.
#   - Publicação: o David autorizou publicar no GitHub (2026-12-12),
#     mas o conector GitHub do Muse só envia texto UTF-8 — não cria
#     release nem sobe binário. Manifesto/README/scripts dá para
#     automatizar daqui; o upload do techcraft.exe na release é o
#     passo manual do David (pela web ou com o gh logado, comando
#     impresso no fim deste script).
set -euo pipefail

REPO="DavidSantos-44/techcraft"
EXE_SRC="${1:?uso: publicar-release.sh <exe-novo> <version> <label> [notas...]}"
VERSION="${2:?informe a version (inteiro crescente)}"
LABEL="${3:?informe o label, ex. v-sons}"
shift 3
NOTES="${*:-}"

case "$VERSION" in
  ''|*[!0-9]*) echo "ERRO: version deve ser inteiro positivo: $VERSION" >&2; exit 1 ;;
esac
[ "$VERSION" -ge 1 ] || { echo "ERRO: version >= 1" >&2; exit 1; }
[ -f "$EXE_SRC" ] || { echo "ERRO: exe não encontrado: $EXE_SRC" >&2; exit 1; }

cd "$(dirname "$0")"
OUT="release-v${VERSION}"
mkdir -p "$OUT"
cp "$EXE_SRC" "$OUT/techcraft.exe"

SHA256="$(sha256sum "$OUT/techcraft.exe" | awk '{print $1}')"
SIZE="$(stat -c %s "$OUT/techcraft.exe")"
# URL do asset "latest" (o manifesto aponta sempre para a mais recente;
# o hash/tamanho travam exatamente este exe).
URL="https://github.com/${REPO}/releases/latest/download/techcraft.exe"

python3 - "$OUT/techcraft-manifest.json" "$VERSION" "$LABEL" "$URL" "$SHA256" "$SIZE" "$NOTES" <<'PY'
import json, sys
path, version, label, url, sha256, size, notes = sys.argv[1:8]
manifest = {
    "version": int(version),
    "label": label,
    "url": url,
    "sha256": sha256,
    "size": int(size),
    "notes": notes,
}
with open(path, "w", encoding="utf-8") as f:
    json.dump(manifest, f, ensure_ascii=False, indent=2)
    f.write("\n")
print(json.dumps(manifest, ensure_ascii=False, indent=2))
PY

TAG="v${VERSION}-${LABEL}"
echo
echo "Assets prontos em $OUT/: techcraft.exe ($SIZE bytes, sha256 $SHA256)"
echo "                  e techcraft-manifest.json"
echo
echo "Para publicar (precisa do gh logado na conta do David):"
echo "  gh release create $TAG $OUT/techcraft.exe $OUT/techcraft-manifest.json \\"
echo "      --repo $REPO --title \"TechCraft $LABEL\" --notes \"$NOTES\""
echo
echo "Se a release $TAG já existir e for só trocar os assets:"
echo "  gh release upload $TAG $OUT/techcraft.exe $OUT/techcraft-manifest.json --repo $REPO --clobber"
echo
if command -v gh >/dev/null 2>&1 && gh auth status >/dev/null 2>&1; then
  read -r -p "Publicar agora com gh release create? [s/N] " RESP
  if [ "$RESP" = "s" ] || [ "$RESP" = "S" ]; then
    gh release create "$TAG" "$OUT/techcraft.exe" "$OUT/techcraft-manifest.json" \
      --repo "$REPO" --title "TechCraft $LABEL" --notes "$NOTES"
    echo "Publicado. Manifesto: https://github.com/${REPO}/releases/latest/download/techcraft-manifest.json"
  else
    echo "Não publicado. Rode o comando acima quando confirmar."
  fi
else
  echo "(gh não logado aqui: nada foi publicado, só os arquivos foram gerados.)"
fi
