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
            foreach ($name in @('gui/container/inventory','block/oak_log_top','block/dark_oak_log','block/dark_oak_log_top','block/pumpkin_top','block/smooth_stone','block/smooth_stone_slab_side','block/furnace_front','block/furnace_side','block/smoker_front','block/smoker_side','block/smoker_bottom','block/furnace_front_on','block/smoker_front_on','item/oak_door')) {
                    $entry = $archive.GetEntry("assets/minecraft/textures/$name.png")
                    if ($null -eq $entry -or $entry.Length -lt 8) { return }
                    $png = $entry.Open()
                    try {
                        foreach ($byte in @(137,80,78,71,13,10,26,10)) {
                            if ($png.ReadByte() -ne $byte) { return }
                        }
                    } finally { $png.Dispose() }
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
    if (-not $jar) {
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
            $dialog.Title = 'Visual B: selecione o JAR da sua instalacao do Minecraft Java'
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
    $java = if ($env:TECHCRAFT_JAVA_REF) { Compatible $env:TECHCRAFT_JAVA_REF } else { Resolve-Java }
    if (-not $java -and $env:TECHCRAFT_JAVA_REF -and -not $CheckOnly) { $java = Resolve-Java }
    if (-not $java) { throw 'Nenhum Minecraft Java local com as texturas desta bancada. Nenhum mundo foi aberto.' }
    $paths = @($PSScriptRoot, (Join-Path $PSScriptRoot 'mundos'))
    foreach ($name in @('qa-texturas-no-mundo','qa-texturas-no-criativo')) {
        $paths += Join-Path $PSScriptRoot "mundos/$name"
        $save = Join-Path $PSScriptRoot "mundos/$name/mundo.dvxl"
        if (-not (Test-Path -LiteralPath $save -PathType Leaf)) { throw 'Extraia o pacote inteiro: mundo da bancada ausente.' }
        $paths += $save
    }
    foreach ($path in $paths) {
        $item = Get-Item -LiteralPath $path -Force
        if ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) {
            throw 'A bancada nao aceita atalhos para outros mundos.'
        }
    }
    if ($CheckOnly) { exit 0 }
    $env:TECHCRAFT_JAVA_REF = $java
    $env:TEXTURAS_MINECRAFT = $null
    $env:TECHCRAFT_QA_TERRENO = $null
    $env:TECHCRAFT_QA_CIDADE_STREAMING_ROOT = $null
    $env:TECHCRAFT_QA_PHANTOM_ROOT = $null
    $env:TECHCRAFT_QA_END_NATIVO_ROOT = $null
    $env:TECHCRAFT_QA_SHULKER_ROOT = $null
    $env:TECHCRAFT_UPDATE_URL = 'off'
    $env:TECHCRAFT_QA_ICONES = '1'
    $game = Start-Process -FilePath (Join-Path $PSScriptRoot 'TechCraft-Visual-B.exe') -WorkingDirectory $PSScriptRoot -Wait -PassThru
    exit $game.ExitCode
} catch {
    Write-Host $_.Exception.Message
    exit 1
}
