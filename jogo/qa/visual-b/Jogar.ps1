param([switch]$ResolveOnly, [switch]$CidadeEnd, [switch]$CidadeStreaming, [switch]$NavioPrimeiro, [switch]$Phantom, [switch]$CheckOnly, [switch]$PhantomClock)
$phantomQa = $Phantom -or $PhantomClock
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
    if (-not $jar -and -not $ResolveOnly) {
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
    if (-not $jar -and -not ($ResolveOnly -or $CheckOnly)) {
        Add-Type -AssemblyName System.Windows.Forms
        $dialog = New-Object Windows.Forms.OpenFileDialog
        try {
            $dialog.Title = 'Visual B: selecione o JAR da sua instalacao do Minecraft Java'
            $dialog.Filter = 'Minecraft Java (*.jar)|*.jar'
            if ($dialog.ShowDialog() -eq [Windows.Forms.DialogResult]::OK) {
                $jar = Compatible $dialog.FileName
                if (-not $jar) { throw 'Esse JAR nao tem as texturas do cliente Minecraft Java.' }
            }
        } finally { $dialog.Dispose() }
    }
    if ($jar -and -not $phantomQa) {
        @{path=$jar;sha256=(Get-FileHash -LiteralPath $jar).Hash.ToLowerInvariant()} |
            ConvertTo-Json -Compress | Set-Content -LiteralPath $pin -Encoding UTF8
    }
    return $jar
}

try {
    if (($Phantom -and $PhantomClock) -or ($phantomQa -and ($CidadeEnd -or $CidadeStreaming -or $NavioPrimeiro))) {
        throw 'Selecione uma unica bancada.'
    }
    if (-not ($CidadeEnd -or $CidadeStreaming -or $phantomQa) -and -not $env:TEXTURAS_MINECRAFT -and -not $env:TECHCRAFT_JAVA_REF) {
        $java = Resolve-Java
        if ($java) { $env:TECHCRAFT_JAVA_REF = $java }
    }
    if ($ResolveOnly) {
        if (-not $env:TECHCRAFT_JAVA_REF) { exit 2 }
        $env:TECHCRAFT_JAVA_REF
        exit 0
    }
    $env:TECHCRAFT_QA_TERRENO = $null
    $env:TECHCRAFT_UPDATE_URL = 'off'
    $workDir = $PSScriptRoot
    $env:TECHCRAFT_QA_CIDADE_STREAMING_ROOT = $null
    $env:TECHCRAFT_QA_PHANTOM_ROOT = $null
    if ($NavioPrimeiro -and (-not $CidadeStreaming -or $CidadeEnd -or $Phantom)) {
        throw 'Use Jogar-navio-End.cmd para a bancada do navio.'
    }
    if ($CidadeEnd -or $CidadeStreaming) {
        $java = Compatible $env:TECHCRAFT_JAVA_REF
        if (-not $java) { $java = Resolve-Java }
        if (-not $java) { throw 'A cidade precisa do JAR da sua instalacao local do Minecraft Java.' }
        $env:TECHCRAFT_JAVA_REF = $java
        . (Join-Path $PSScriptRoot 'Cidade-End-Qa.ps1')
        $generatorExe = Join-Path $PSScriptRoot 'dot_qa_cidade_salva.exe'
        if (-not (Test-Path -LiteralPath $generatorExe -PathType Leaf)) { throw 'Gerador da cidade ausente no pacote.' }
        $workDir = Get-OrCreateCidadeRoot $PSScriptRoot $java {
            param($source, $destination)
            if ($NavioPrimeiro) {
                & $generatorExe $source $destination '--streaming' '--ship-first'
            } elseif ($CidadeStreaming) {
                & $generatorExe $source $destination '--streaming'
            } else {
                & $generatorExe $source $destination
            }
            if ($LASTEXITCODE -ne 0) { throw 'A cidade nao foi criada ou nao reabriu corretamente.' }
        } $CidadeStreaming.IsPresent $NavioPrimeiro.IsPresent
        if ($CidadeStreaming) { $env:TECHCRAFT_QA_CIDADE_STREAMING_ROOT = $workDir }
    }
    if ($phantomQa) {
        # No ZIP consolidado o relógio tem uma raiz própria; na
        # validação independente a própria pasta da bancada é a raiz.
        if ($PhantomClock) {
            $isolated = Join-Path $PSScriptRoot 'qa-phantom-relogio'
            if (Test-Path -LiteralPath $isolated -PathType Container) {
                $workDir = $isolated
            }
        }
        $java = if ($env:TECHCRAFT_JAVA_REF) { Compatible $env:TECHCRAFT_JAVA_REF } else { Resolve-Java }
        if (-not $java) { throw 'JAR local do Minecraft Java nao encontrado. A previa nao abriu nem alterou o mundo.' }
        $validator = Join-Path $PSScriptRoot 'dot_qa_phantom.exe'
        if (-not (Test-Path -LiteralPath $validator -PathType Leaf)) { throw 'Verificador ausente. Extraia o pacote inteiro.' }
        $checkMode = if ($PhantomClock) { '--check-clock' } else { '--check' }
        & $validator $checkMode $java $workDir
        if ($LASTEXITCODE -ne 0) { throw 'O JAR local ou a arena nao passou na verificacao. Nenhum mundo foi alterado.' }
        if ($CheckOnly) { exit 0 }
        $env:TEXTURAS_MINECRAFT = $null
        $env:TECHCRAFT_JAVA_REF = $java
        $env:TECHCRAFT_QA_PHANTOM_ROOT = $workDir
    }
    $game = Start-Process -FilePath (Join-Path $PSScriptRoot 'TechCraft-Visual-B.exe') -WorkingDirectory $workDir -Wait -PassThru
    exit $game.ExitCode
} catch {
    Write-Host $_.Exception.Message
    exit 1
}
