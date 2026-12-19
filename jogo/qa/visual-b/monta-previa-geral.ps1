param(
    [Parameter(Mandatory=$true)][string]$OutputRoot,
    [Parameter(Mandatory=$true)][string]$EndFixture
)
$ErrorActionPreference = 'Stop'
if ((git rev-parse HEAD).Trim() -cne $env:GITHUB_SHA) { throw 'Fonte diferente do CI.' }
$build = 'jogo/target/release'
New-Item -ItemType Directory -Path $OutputRoot | Out-Null
$qa = Join-Path $OutputRoot 'qa-end-nativo'
& "$build/examples/dot_qa_quatro_texturas.exe" $qa
if ($LASTEXITCODE -ne 0) { throw 'Mundos de texturas nao foram preparados.' }
$phantomStage = Join-Path $env:RUNNER_TEMP 'techcraft-phantom-montagem'
& "$build/examples/dot_qa_phantom.exe" '--clock' $phantomStage
if ($LASTEXITCODE -ne 0) { throw 'O mundo do phantom nao foi preparado.' }
Move-Item -LiteralPath (Join-Path $phantomStage 'mundos/qa-phantom-relogio') -Destination (Join-Path $qa 'mundos')
Remove-Item -LiteralPath $phantomStage -Recurse
foreach ($file in @('Jogar-Geral.cmd','Jogar-Geral.ps1')) {
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot $file) -Destination $OutputRoot
}
Copy-Item -LiteralPath "$build/jogo-voxel-david.exe" -Destination (Join-Path $OutputRoot 'TechCraft-Visual-B.exe')
Copy-Item -LiteralPath "$build/examples/dot_qa_navio_geral.exe" -Destination (Join-Path $OutputRoot 'Preparar-Navio.exe')
Copy-Item -LiteralPath "$build/examples/dot_qa_phantom.exe" -Destination $OutputRoot
'off' | Set-Content -Encoding ascii -LiteralPath (Join-Path $qa 'atualizador.txt')

# JAR sintético exclusivamente fora do pacote. Texturas genéricas
# mínimas atendem os seletores; o arquivo não é distribuído.
@'
import base64, struct, sys, zipfile, zlib
def png(color, height=16):
    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    scanline = bytes([0]) + bytes(color) * 16
    return (b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">2I5B", 16, height, 8, 6, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(scanline * height)) + chunk(b"IEND", b""))
with zipfile.ZipFile(sys.argv[1], "a") as z:
    for name, color in {
        "stone": (111, 117, 126, 255), "dirt": (109, 67, 41, 255),
        "grass_block_top": (59, 161, 38, 255), "grass_block_side": (90, 118, 36, 255),
        "sand": (225, 208, 139, 255), "gravel": (106, 99, 93, 255),
        "oak_log": (78, 49, 22, 255), "oak_leaves": (26, 108, 19, 255),
        "water_still": (20, 75, 221, 150)
    }.items():
        z.writestr(f"assets/minecraft/textures/block/{name}.png", png(color, 512 if name == "water_still" else 16))
    z.writestr("assets/minecraft/textures/entity/phantom.png", base64.b64decode("iVBORw0KGgoAAAANSUhEUgAAAEAAAABACAYAAACqaXHeAAAAmElEQVR4nO3QMREAIBDAsNeCE4ShHWRkoEP2Xmftc382OkBrgA7QGqADtAboAK0BOkBrgA7QGqADtAboAK0BOkBrgA7QGqADtAboAK0BOkBrgA7QGqADtAboAK0BOkBrgA7QGqADtAboAK0BOkBrgA7QGqADtAboAK0BOkBrgA7QGqADtAboAK0BOkBrgA7QGqADtAboAO0BBGDxtDmzbQwAAAAASUVORK5CYII="))
'@ | python - $EndFixture
if ($LASTEXITCODE -ne 0) { throw 'Falhou o JAR sintético.' }
$copy = Join-Path $env:RUNNER_TEMP 'techcraft-geral-verificacao'
Copy-Item -LiteralPath $OutputRoot -Destination $copy -Recurse
$launcher = Join-Path $copy 'Jogar-Geral.ps1'
$env:TECHCRAFT_JAVA_REF = Join-Path $copy 'ausente.jar'
& powershell.exe -NoProfile -ExecutionPolicy Bypass -File $launcher -CheckOnly
if ($LASTEXITCODE -eq 0) { throw 'Previa aceitou JAR inexistente.' }
$env:TECHCRAFT_JAVA_REF = $EndFixture
$check = @(powershell.exe -NoProfile -ExecutionPolicy Bypass -File $launcher -CheckOnly)
if ($LASTEXITCODE -ne 0 -or $check -cnotcontains 'GENERAL_PREFLIGHT_OK') { throw ('Falhou o unico lancador: ' + ($check -join '; ')) }
$prepared = @(powershell.exe -NoProfile -ExecutionPolicy Bypass -File $launcher -PrepararSemAbrir)
if ($LASTEXITCODE -ne 0 -or -not ($prepared -cmatch '^END_GENERAL_READY seed=')) { throw ('Falhou o preparo local do navio: ' + ($prepared -join '; ')) }
$path = Join-Path $copy 'qa-end-nativo/mundos/qa-navio-do-end/mundo.dvxl'
$hash = (Get-FileHash -LiteralPath $path).Hash
$again = @(powershell.exe -NoProfile -ExecutionPolicy Bypass -File $launcher -PrepararSemAbrir)
if ($LASTEXITCODE -ne 0 -or -not ($again -cmatch '^END_GENERAL_READY seed=') -or
    (Get-FileHash -LiteralPath $path).Hash -cne $hash) {
    throw 'O lancador mexeu no save anterior do navio.'
}
@("TECHCRAFT_TEST_GENERAL_ROOT=$(Join-Path $copy 'qa-end-nativo')",
  "TECHCRAFT_TEST_GENERAL_JAVA=$EndFixture") | Out-File -LiteralPath $env:GITHUB_ENV -Append
Write-Output 'GENERAL_LAUNCHER_OK'

@('PREVIA GERAL 2 TECHCRAFT - REPARO VISUAL',
  'Extraia o ZIP em pasta nova e abra somente Jogar-Geral.cmd.',
  'Para trocar de teste: Esc > Salvar e sair para o menu > Jogar. Nao feche o jogo.',
  '',
  '1. QA Texturas no Mundo: veja grama, copa e praia/fundo perto da costa. Itens roxos nao devem aparecer no chao; folhas nao devem virar rodelas de tronco.',
  '2. QA Texturas no Criativo: pressione E e compare os icones da grade e do cursor (vidro, bau, bancada e mesa de encantamentos).',
  '3. Na mesma tela, pegue armadura de ferro e clique Inventario no topo. Equipe a armadura, veja o retrato e use Catalogo para voltar. Procure Afiacao IV se quiser conferir livros.',
  'Os outros mundos e testes da primeira previa geral continuam disponiveis no mesmo menu.'
  '',
  'Usa o Java da sua instalacao. Os mundos de teste nao mexem nos seus saves. O atualizador esta desligado.',
  'A queda subterranea ainda tem problema visual. A correcao desta previa evita alagamento ao reabrir, nao muda como a queda aparece.') |
    Set-Content -Encoding utf8 -LiteralPath (Join-Path $OutputRoot 'LEIA-TESTE.txt')
$binaryHash = (Get-FileHash -LiteralPath (Join-Path $OutputRoot 'TechCraft-Visual-B.exe')).Hash
@{tipo='previa-geral-2-reparo-visual';fonte=$env:GITHUB_SHA;sha256=$binaryHash} |
    ConvertTo-Json | Set-Content -Encoding utf8 -LiteralPath (Join-Path $OutputRoot 'previa-manifesto.json')
$expected = @('Jogar-Geral.cmd','Jogar-Geral.ps1','TechCraft-Visual-B.exe','Preparar-Navio.exe',
    'dot_qa_phantom.exe','LEIA-TESTE.txt','previa-manifesto.json','qa-end-nativo/atualizador.txt')
foreach ($slug in @('qa-texturas-no-mundo','qa-texturas-no-criativo','qa-phantom-relogio')) {
    $expected += @("qa-end-nativo/mundos/$slug/meta.cfg","qa-end-nativo/mundos/$slug/mundo.dvxl")
}
$files = @(Get-ChildItem -LiteralPath $OutputRoot -Recurse -File -Force)
if ($files.Count -ne $expected.Count) { throw 'Quantidade inesperada de arquivos na previa geral.' }
foreach ($relative in $expected) {
    $item = Get-Item -LiteralPath (Join-Path $OutputRoot $relative) -Force
    if ($item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw 'Arquivo inesperado na previa geral.'
    }
}
Write-Output 'GENERAL_PACKAGE_OK'
