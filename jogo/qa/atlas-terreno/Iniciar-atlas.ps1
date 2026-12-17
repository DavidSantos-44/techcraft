param(
    [Parameter(Mandatory)][ValidateSet('procedural', 'original')][string]$Mode,
    [Parameter(Mandatory)][ValidateSet('A', 'B')][string]$Side,
    [switch]$ResolveOnly
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression.FileSystem
$required = @('stone','dirt','grass_block_top','grass_block_side','sand',
              'gravel','oak_log','oak_leaves','water_still')

function Get-CompatibleJar([string]$Path) {
    if (-not $Path -or [IO.Path]::GetExtension($Path) -ine '.jar' -or
        -not (Test-Path -LiteralPath $Path -PathType Leaf)) { return }
    $full = (Get-Item -LiteralPath $Path).FullName
    try {
        $archive = [IO.Compression.ZipFile]::OpenRead($full)
        try {
            foreach ($name in $required) {
                if ($null -eq $archive.GetEntry("assets/minecraft/textures/block/$name.png")) { return }
            }
            return $full
        } finally { $archive.Dispose() }
    } catch [IO.InvalidDataException] { return } catch [IO.IOException] { return }
}

function Find-InstalledJar {
    if ($env:TECHCRAFT_JAVA_REF) {
        $explicit = Get-CompatibleJar $env:TECHCRAFT_JAVA_REF
        if (-not $explicit) { throw 'TECHCRAFT_JAVA_REF nao aponta para um JAR Java compativel.' }
        return $explicit
    }
    $roots = @()
    if ($env:APPDATA) { $roots += (Join-Path $env:APPDATA '.minecraft') }
    if ($env:MINECRAFT_HOME) { $roots += $env:MINECRAFT_HOME }
    # Prefer the reference if present; otherwise accept an installed Java version
    # with the required texture entries, not server/loader JARs.
    foreach ($root in $roots) {
        $preferred = Get-CompatibleJar (Join-Path $root 'versions/1.21.1/1.21.1.jar')
        if ($preferred) { return $preferred }
    }
    $candidates = @(
        foreach ($root in $roots) {
            $versions = Join-Path $root 'versions'
            if (Test-Path -LiteralPath $versions -PathType Container) {
                Get-ChildItem -LiteralPath $versions -Directory | ForEach-Object {
                    Get-ChildItem -LiteralPath $_.FullName -Filter '*.jar' -File
                }
            }
        }
    )
    foreach ($file in ($candidates | Sort-Object -Property LastWriteTimeUtc,FullName -Descending)) {
        $compatible = Get-CompatibleJar $file.FullName
        if ($compatible) { return $compatible }
    }
}

function Select-InstalledJar {
    Add-Type -AssemblyName System.Windows.Forms
    $dialog = New-Object Windows.Forms.OpenFileDialog
    try {
        $dialog.Title = 'Selecione o JAR do Minecraft Java instalado'
        $dialog.Filter = 'Minecraft Java (*.jar)|*.jar'
        if ($env:APPDATA) {
            $versions = Join-Path $env:APPDATA '.minecraft/versions'
            if (Test-Path -LiteralPath $versions -PathType Container) {
                $dialog.InitialDirectory = $versions
            }
        }
        if ($dialog.ShowDialog() -ne [Windows.Forms.DialogResult]::OK) {
            throw 'Selecao cancelada. Nenhum teste foi iniciado.'
        }
        $picked = Get-CompatibleJar $dialog.FileName
        if (-not $picked) { throw 'Esse JAR nao contem as texturas de terreno do cliente Java.' }
        return $picked
    } finally { $dialog.Dispose() }
}

try {
    if (($Side -eq 'A') -ne ($Mode -eq 'procedural')) { throw 'Modo de teste incorreto.' }
    $results = Join-Path $PSScriptRoot 'Resultados'
    [void][IO.Directory]::CreateDirectory($results)
    $pinPath = Join-Path $results 'referencia-java.json'
    if (Test-Path -LiteralPath $pinPath -PathType Leaf) {
        $pin = Get-Content -LiteralPath $pinPath -Raw | ConvertFrom-Json
        $jar = Get-CompatibleJar $pin.path
        if (-not $jar) { throw 'A referencia usada no teste sumiu. Extraia a previa em uma pasta nova e repita A e B.' }
        $sha = (Get-FileHash -LiteralPath $jar -Algorithm SHA256).Hash.ToLowerInvariant()
        if ($sha -cne $pin.sha256) { throw 'O JAR mudou entre os testes. Extraia a previa em uma pasta nova e repita A e B.' }
    } else {
        $jar = Find-InstalledJar
        if (-not $jar -and -not $ResolveOnly) { $jar = Select-InstalledJar }
        if (-not $jar) { throw 'Nenhum JAR compativel do Minecraft Java encontrado.' }
        $sha = (Get-FileHash -LiteralPath $jar -Algorithm SHA256).Hash.ToLowerInvariant()
        # CreateNew prevents two first launches from choosing different versions.
        $json = [Text.Encoding]::UTF8.GetBytes((@{ path = $jar; sha256 = $sha } | ConvertTo-Json -Compress))
        $file = [IO.File]::Open($pinPath,[IO.FileMode]::CreateNew,[IO.FileAccess]::Write,[IO.FileShare]::None)
        try { $file.Write($json,0,$json.Length) } finally { $file.Dispose() }
    }
    if ($ResolveOnly) { $jar; exit 0 }

    $env:TECHCRAFT_QA_TERRENO = $Mode
    $env:TECHCRAFT_UPDATE_URL = 'off'
    $env:TEXTURAS_MINECRAFT = $jar
    $env:DADOS_MINECRAFT = $jar
    $run = Join-Path $results ($Side + '-' + [Guid]::NewGuid().ToString('N').Substring(0,12))
    [void][IO.Directory]::CreateDirectory($run)
    foreach ($name in @('techcraft-atlas.exe','atualizador.txt')) {
        Copy-Item -LiteralPath (Join-Path $PSScriptRoot $name) -Destination $run
    }
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'mundos-qa') -Destination (Join-Path $run 'mundos') -Recurse
    $report = Join-Path $run 'resultado-atlas.txt'
    Write-Host ("Referencia Java: " + [IO.Path]::GetFileName($jar))
    Write-Host 'Aguarde a medicao sem mover a camera ou redimensionar a janela.'
    Write-Host ("Resultado em " + $report)
    $game = Start-Process -FilePath (Join-Path $run 'techcraft-atlas.exe') -WorkingDirectory $run -Wait -PassThru
    if ($game.ExitCode -ne 0 -or -not (Test-Path -LiteralPath $report -PathType Leaf)) {
        throw 'Nenhuma medicao foi concluida. Abra jogo.log na pasta exibida acima para ver o motivo.'
    }
    [IO.File]::AppendAllText($report, ("`r`njava_sha256=" + $sha + "`r`n"))
    exit 0
} catch {
    Write-Host $_.Exception.Message
    exit 1
}
