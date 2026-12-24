param(
    [Parameter(Mandatory=$true)][string]$OutputRoot,
    [Parameter(Mandatory=$true)][string]$EndFixture
)
$ErrorActionPreference = 'Stop'
if ((git rev-parse HEAD).Trim() -cne $env:GITHUB_SHA) { throw 'Fonte diferente do CI.' }
$build = 'jogo/target/release'
& "$build/examples/dot_qa_quatro_texturas.exe" $OutputRoot
if ($LASTEXITCODE -ne 0) { throw 'Mundos de texturas nao foram preparados.' }
$qa = Join-Path $OutputRoot 'qa-end-nativo'
New-Item -ItemType Directory -Path $qa | Out-Null
foreach ($file in @('Jogar-quatro-texturas.cmd','Jogar-quatro-texturas.ps1','Jogar-End-Nativo.cmd','Jogar-End-Nativo.ps1')) {
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot $file) -Destination $OutputRoot
}
$clockRoot = Join-Path $OutputRoot 'qa-phantom-relogio'
$clockProbe = "$build/examples/dot_qa_phantom.exe"
& $clockProbe --clock $clockRoot
if ($LASTEXITCODE -ne 0) { throw 'O save do relogio nao foi criado.' }
Copy-Item -LiteralPath $clockProbe -Destination $OutputRoot
foreach ($file in @('Jogar-phantom-relogio.cmd','Jogar.ps1')) {
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot $file) -Destination $OutputRoot
}
$sourceExe = "$build/jogo-voxel-david.exe"
$exe = Join-Path $OutputRoot 'TechCraft-Visual-B.exe'
Copy-Item -LiteralPath $sourceExe -Destination $exe
Copy-Item -LiteralPath "$build/examples/dot_escolhe_seed_navio.exe" -Destination (Join-Path $OutputRoot 'Verificar-Navio.exe')
foreach ($root in @($OutputRoot,$qa,$clockRoot)) {
    'off' | Set-Content -Encoding ascii -LiteralPath (Join-Path $root 'atualizador.txt')
}
$exeHash = (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash
if ($exeHash -cne (Get-FileHash -LiteralPath $sourceExe -Algorithm SHA256).Hash) {
    throw 'Binario do pacote diferente do compilado.'
}
& (Join-Path $PSScriptRoot 'testa-quatro-texturas.ps1') -PackageRoot $OutputRoot
Write-Output 'TEXTURES_LAUNCHER_OK'

# Acrescenta somente nomes sinteticos de texturas exigidos pelo
# localizador do End. Esta fixture temporaria jamais entra no pacote.
@'
import sys, zipfile
with zipfile.ZipFile(sys.argv[1], "a") as z:
    for n in ("stone","dirt","grass_block_top","grass_block_side","sand","gravel","oak_log","oak_leaves","water_still"):
        z.writestr(f"assets/minecraft/textures/block/{n}.png", b"fixture only; not rendered")
'@ | python - $EndFixture
if ($LASTEXITCODE -ne 0) { throw 'Falhou a fixture do resolvedor.' }
$launcher = Join-Path $OutputRoot 'Jogar-End-Nativo.ps1'
$env:TECHCRAFT_JAVA_REF = Join-Path $qa 'arquivo-inexistente.jar'
$bad = @(powershell.exe -NoProfile -ExecutionPolicy Bypass -File $launcher -CheckOnly)
if ($LASTEXITCODE -eq 0 -or -not ($bad -match 'Nenhum JAR')) { throw 'JAR ausente aceito.' }
$env:TECHCRAFT_JAVA_REF = $EndFixture
$before = (Get-FileHash -LiteralPath $EndFixture).Hash
$good = @(powershell.exe -NoProfile -ExecutionPolicy Bypass -File $launcher -CheckOnly)
if ($LASTEXITCODE -ne 0 -or $good -cnotcontains 'END_QA_SEED=81') {
    throw ('Lancador nao selecionou seed: ' + ($good -join '; '))
}
if ($before -cne (Get-FileHash -LiteralPath $EndFixture).Hash -or (Test-Path -LiteralPath (Join-Path $qa 'mundos'))) {
    throw 'A checagem de seed alterou arquivos.'
}
Write-Output 'END_NATIVE_LAUNCHER_OK'
& (Join-Path $PSScriptRoot 'testa-phantom.ps1') -PackageRoot $OutputRoot -Clock

@('1. Abra Jogar-quatro-texturas.cmd e escolha QA Texturas no Mundo.',
  '   Compare os fornos acesos a frente com os apagados na fileira e olhe a porta e a escada no chao.',
  '   Na fileira do meio: tochas, escada de mao, alcapao e quatro trilhos. Nenhum deve parecer um cubo.',
  '   Na fileira dos blocos: compare cerca, muro e portao com os tres itens no chao.',
  '   Tambem ha QA Texturas no Criativo, se quiser comparar os icones.',
  '2. Se ainda nao testou o navio, abra Jogar-End-Nativo.cmd.',
  '   Crie um mundo novo no Criativo com a seed indicada, pressione F7 e recolha o elitro na cabine.',
  '   Salve e reabra o mesmo mundo: a moldura deve continuar vazia.',
  '3. No Jogar-phantom-relogio.cmd, escolha QA Phantom Relogio.',
  '   Olhe acima; o phantom deve chegar depois do inicio da simulacao.',
  '   Ao derrotar, recolha uma membrana; salve e reabra, sem novo phantom.',
  '   Sorteio controlado na bancada; o spawn normal continua desligado.',
  'A previa so usa recursos do seu Minecraft Java local; nao baixa nem inclui esses arquivos.',
  'Esta versao corrige alagamento ao reabrir cavernas; nao altera a forma da agua.',
  'Os testes usam mundos separados. O atualizador esta desligado.') |
    Set-Content -Encoding utf8 -LiteralPath (Join-Path $OutputRoot 'LEIA-TESTE.txt')
@{tipo='conectores-end-aquifero-phantom-qa';fonte=$env:GITHUB_SHA;sha256=$exeHash} |
    ConvertTo-Json | Set-Content -Encoding utf8 -LiteralPath (Join-Path $OutputRoot 'previa-manifesto.json')
$expected = @(
    'Jogar-quatro-texturas.cmd','Jogar-quatro-texturas.ps1','Jogar-End-Nativo.cmd','Jogar-End-Nativo.ps1',
    'TechCraft-Visual-B.exe','Verificar-Navio.exe','atualizador.txt','qa-end-nativo/atualizador.txt',
    'Jogar-phantom-relogio.cmd','Jogar.ps1','dot_qa_phantom.exe',
    'qa-phantom-relogio/atualizador.txt','qa-phantom-relogio/mundos/qa-phantom-relogio/meta.cfg',
    'qa-phantom-relogio/mundos/qa-phantom-relogio/mundo.dvxl',
    'LEIA-TESTE.txt','previa-manifesto.json',
    'mundos/qa-texturas-no-mundo/meta.cfg','mundos/qa-texturas-no-mundo/mundo.dvxl',
    'mundos/qa-texturas-no-criativo/meta.cfg','mundos/qa-texturas-no-criativo/mundo.dvxl'
)
$files = @(Get-ChildItem -LiteralPath $OutputRoot -Recurse -File -Force)
if ($files.Count -ne $expected.Count) { throw 'Quantidade inesperada de arquivos no pacote.' }
foreach ($relative in $expected) {
    $item = Get-Item -LiteralPath (Join-Path $OutputRoot $relative) -Force
    if ($item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw 'Pacote fora da lista: arquivos isolados de QA apenas, sem recursos do Java.'
    }
}
Write-Output 'END_TEXTURES_PHANTOM_PACKAGE_OK'
