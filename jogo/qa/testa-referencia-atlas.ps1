$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
$root = Join-Path ([IO.Path]::GetTempPath()) ('techcraft-atlas-test-' + [Guid]::NewGuid().ToString('N'))
$env:APPDATA = Join-Path $root 'perfil com espaco'
$env:MINECRAFT_HOME = $null
$env:TECHCRAFT_JAVA_REF = $null
try {
    $bin = Join-Path $root 'previa com espaco'
    [void][IO.Directory]::CreateDirectory($bin)
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'atlas-terreno/Iniciar-atlas.ps1') -Destination $bin
    $script = Join-Path $bin 'Iniciar-atlas.ps1'
    $versions = Join-Path $env:APPDATA '.minecraft/versions'
    foreach ($version in @('1.21.8','loader')) {
        [void][IO.Directory]::CreateDirectory((Join-Path $versions $version))
    }
    $good = [IO.Path]::GetFullPath((Join-Path $versions '1.21.8/1.21.8.jar'))
    $names = @('stone','dirt','grass_block_top','grass_block_side','sand',
               'gravel','oak_log','oak_leaves','water_still')
    $jar = [IO.Compression.ZipFile]::Open($good,[IO.Compression.ZipArchiveMode]::Create)
    try { foreach ($name in $names) { [void]$jar.CreateEntry("assets/minecraft/textures/block/$name.png") } }
    finally { $jar.Dispose() }
    Set-Content -LiteralPath (Join-Path $versions 'loader/loader.jar') -Value 'invalid archive'
    $a = & powershell.exe -NoProfile -ExecutionPolicy Bypass -File $script -Mode procedural -Side A -ResolveOnly
    if ($LASTEXITCODE -ne 0 -or $a -cne $good) { throw "A: falha ao resolver versao alternativa: $a" }
    $env:TECHCRAFT_JAVA_REF = Join-Path $versions 'loader/loader.jar'
    $b = & powershell.exe -NoProfile -ExecutionPolicy Bypass -File $script -Mode original -Side B -ResolveOnly
    if ($LASTEXITCODE -ne 0 -or $b -cne $good) { throw "B: nao reutilizou exatamente o JAR de A: $b" }
    $stored = Get-Content -LiteralPath (Join-Path $bin 'Resultados/referencia-java.json') -Raw | ConvertFrom-Json
    if ($stored.sha256 -cne (Get-FileHash -LiteralPath $good).Hash.ToLowerInvariant()) { throw 'Fingerprint incorreta.' }
    $jar = [IO.Compression.ZipFile]::Open($good,[IO.Compression.ZipArchiveMode]::Update)
    try { [void]$jar.CreateEntry('changed') } finally { $jar.Dispose() }
    $c = & powershell.exe -NoProfile -ExecutionPolicy Bypass -File $script -Mode original -Side B -ResolveOnly
    if ($LASTEXITCODE -eq 0 -or $c -notmatch 'O JAR mudou') { throw "JAR alterado deveria bloquear comparacao: $c" }
    Write-Host 'OK: JAR alternativo, arquivo invalido, mesma referencia A/B, hash divergiu e bloqueou.'
} finally {
    if (Test-Path -LiteralPath $root) { Remove-Item -LiteralPath $root -Recurse -Force }
}

# The last child is expected to exit 1. Signal success of the enclosing test.
exit 0
