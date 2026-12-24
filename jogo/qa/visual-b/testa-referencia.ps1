$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
$root = Join-Path ([IO.Path]::GetTempPath()) ('techcraft-b-' + [Guid]::NewGuid().ToString('N'))
$env:TEXTURAS_MINECRAFT = $null
$env:TECHCRAFT_JAVA_REF = $null
try {
    $preview = Join-Path $root 'TechCraft Visual B'
    $old = Join-Path $root 'techcraft-bancada-texturas-ab-java-local-02ac257/Resultados'
    [void][IO.Directory]::CreateDirectory($preview)
    [void][IO.Directory]::CreateDirectory($old)
    $jar = Join-Path $root 'referencia personalizada.jar'
    $zip = [IO.Compression.ZipFile]::Open($jar,[IO.Compression.ZipArchiveMode]::Create)
    try { foreach ($tile in @('stone','dirt','grass_block_top','grass_block_side','sand','gravel','oak_log','oak_leaves','water_still')) {
        [void]$zip.CreateEntry("assets/minecraft/textures/block/$tile.png")
    } } finally { $zip.Dispose() }
    @{path=$jar;sha256=(Get-FileHash -LiteralPath $jar).Hash} | ConvertTo-Json |
        Set-Content -LiteralPath (Join-Path $old 'referencia-java.json') -Encoding UTF8
    $launcher = Join-Path $preview 'Jogar.ps1'
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'Jogar.ps1') -Destination $launcher
    $found = & powershell.exe -NoProfile -ExecutionPolicy Bypass -File $launcher -ResolveOnly
    if ($LASTEXITCODE -ne 0 -or $found -cne $jar) { throw 'Nao recuperou o JAR personalizado usado no A/B.' }
    Remove-Item -LiteralPath (Join-Path $old 'referencia-java.json')
    $found = & powershell.exe -NoProfile -ExecutionPolicy Bypass -File $launcher -ResolveOnly
    if ($LASTEXITCODE -ne 0 -or $found -cne $jar) { throw 'Nao lembrou a referencia depois de tirar o A/B.' }
    Write-Host 'OK: referencia personalizada do A/B reutilizada e lembrada em nova abertura.'
} finally {
    if (Test-Path -LiteralPath $root) { Remove-Item -LiteralPath $root -Recurse -Force }
}
exit 0
