param([switch]$CheckOnly)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression.FileSystem

function Compatible([string]$Path) {
    if (-not $Path -or [IO.Path]::GetExtension($Path) -ine '.jar' -or
        -not (Test-Path -LiteralPath $Path -PathType Leaf)) { return }
    try {
        $archive = [IO.Compression.ZipFile]::OpenRead($Path)
        try {
            foreach ($name in @('stone','dirt','grass_block_top','grass_block_side',
                                 'sand','gravel','oak_log','oak_leaves','water_still')) {
                if ($null -eq $archive.GetEntry("assets/minecraft/textures/block/$name.png")) { return }
            }
            return (Get-Item -LiteralPath $Path).FullName
        } finally { $archive.Dispose() }
    } catch [IO.InvalidDataException] { return } catch [IO.IOException] { return }
}

function From-Pin([string]$Pin) {
    if (-not (Test-Path -LiteralPath $Pin -PathType Leaf)) { return }
    try {
        $data = Get-Content -LiteralPath $Pin -Raw | ConvertFrom-Json
        $jar = Compatible $data.path
        if ($jar -and (Get-FileHash -LiteralPath $jar).Hash -ieq $data.sha256) { return $jar }
    } catch { return }
}

function Resolve-Java {
    $pin = Join-Path $PSScriptRoot 'java-local.json'
    $jar = From-Pin $pin
    if ($jar) { return $jar }
    # Reuse only the reference from the corrected A/B package, if its
    # extracted directory is beside this package or directly in Downloads.
    $places = @((Split-Path -Parent $PSScriptRoot))
    if ($env:USERPROFILE) { $places += (Join-Path $env:USERPROFILE 'Downloads') }
    foreach ($place in ($places | Select-Object -Unique)) {
        if (-not $place -or -not (Test-Path -LiteralPath $place -PathType Container)) { continue }
        $folders = Get-ChildItem -LiteralPath $place -Directory -Filter 'techcraft-bancada-texturas-ab-java-local-02ac257*' -ErrorAction SilentlyContinue
        foreach ($folder in $folders) {
            $oldPin = Join-Path $folder.FullName 'Resultados/referencia-java.json'
            $jar = From-Pin $oldPin
            if ($jar) { break }
        }
        if ($jar) { break }
    }
    if (-not $jar -and -not $CheckOnly) {
        $roots = @($env:MINECRAFT_HOME)
        if ($env:APPDATA) { $roots += (Join-Path $env:APPDATA '.minecraft') }
        foreach ($root in $roots) {
            if (-not $root) { continue }
            $versions = Join-Path $root 'versions'
            if (-not (Test-Path -LiteralPath $versions -PathType Container)) { continue }
            $files = Get-ChildItem -LiteralPath $versions -Directory |
                ForEach-Object { Join-Path $_.FullName ($_.Name + '.jar') } |
                Where-Object { Test-Path -LiteralPath $_ -PathType Leaf } |
                ForEach-Object { Get-Item -LiteralPath $_ } | Sort-Object -Property @{Expression={$_.Name -eq '1.21.1.jar'};Descending=$true},@{Expression='LastWriteTimeUtc';Descending=$true}
            foreach ($file in $files) {
                $jar = Compatible $file.FullName
                if ($jar) { break }
            }
            if ($jar) { break }
        }
    }
    if (-not $jar -and -not $CheckOnly) {
        Add-Type -AssemblyName System.Windows.Forms
        $dialog = New-Object Windows.Forms.OpenFileDialog
        try {
            $dialog.Title = 'Navio do End: selecione o JAR do seu Minecraft Java'
            $dialog.Filter = 'Minecraft Java (*.jar)|*.jar'
            if ($dialog.ShowDialog() -eq [Windows.Forms.DialogResult]::OK) {
                $jar = Compatible $dialog.FileName
                if (-not $jar) { throw 'Esse JAR nao tem as texturas do cliente Minecraft Java.' }
            }
        } finally { $dialog.Dispose() }
    }
    return $jar
}

try {
    $exe = Join-Path $PSScriptRoot 'TechCraft-Visual-B.exe'
    if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) {
        $exe = Join-Path $PSScriptRoot 'TechCraft-End-Nativo.exe'
    }
    $seedTool = Join-Path $PSScriptRoot 'Verificar-Navio.exe'
    $qa = Join-Path $PSScriptRoot 'qa-end-nativo'
    foreach ($path in @($exe,$seedTool,(Join-Path $qa 'atualizador.txt'))) {
        if (-not (Test-Path -LiteralPath $path -PathType Leaf)) {
            throw 'Extraia o ZIP inteiro antes de abrir o teste.'
        }
    }
    $worlds = Join-Path $qa 'mundos'
    foreach ($path in @($qa,$worlds)) {
        if (Test-Path -LiteralPath $path) {
            $item = Get-Item -LiteralPath $path -Force
            if (-not $item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
                throw 'A pasta do teste nao pode ser um atalho para outros mundos.'
            }
        }
    }
    if ((Get-Content -LiteralPath (Join-Path $qa 'atualizador.txt') -Raw).Trim() -cne 'off') {
        throw 'O atualizador da previa precisa estar desligado.'
    }
    $java = if ($env:TECHCRAFT_JAVA_REF) { Compatible $env:TECHCRAFT_JAVA_REF } else { Resolve-Java }
    if (-not $java -and $env:TECHCRAFT_JAVA_REF -and -not $CheckOnly) { $java = Resolve-Java }
    if (-not $java) { throw 'Nenhum JAR local compativel. Nenhum mundo foi aberto.' }
    $probe = @(& $seedTool $java 2>$null)
    $probeStatus = $LASTEXITCODE
    $match = $probe | Where-Object { $_ -cmatch '^END_QA_SEED=(8[1-9]|9[0-9]|10[0-4])$' } | Select-Object -First 1
    if ($probeStatus -ne 0 -or -not $match) {
        throw 'Nao encontrei uma rota de navio jogavel nesse Java local. Nenhum mundo foi criado.'
    }
    $seed = $match.Split('=')[1]
    if ($CheckOnly) { Write-Output "END_QA_SEED=$seed"; exit 0 }
    $env:TECHCRAFT_JAVA_REF = $java
    $env:TEXTURAS_MINECRAFT = $null
    $env:TECHCRAFT_QA_TERRENO = $null
    $env:TECHCRAFT_QA_CIDADE_STREAMING_ROOT = $null
    $env:TECHCRAFT_QA_SHULKER_ROOT = $null
    $env:TECHCRAFT_QA_PHANTOM_ROOT = $null
    $env:TECHCRAFT_QA_END_NATIVO_ROOT = (Get-Item -LiteralPath $qa).FullName
    $env:TECHCRAFT_UPDATE_URL = 'off'
    $env:TECHCRAFT_QA_ICONES = '1'
    Write-Host "Crie um Mundo Novo no Criativo com a seed $seed. Ao entrar, pressione F7."
    Write-Host "Recolha o elitro e salve. Reabra o mesmo mundo: a moldura deve ficar vazia."
    $game = Start-Process -FilePath $exe -WorkingDirectory $qa -Wait -PassThru
    exit $game.ExitCode
} catch {
    Write-Host $_.Exception.Message
    exit 1
}
