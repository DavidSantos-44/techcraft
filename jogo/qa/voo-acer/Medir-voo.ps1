param([switch]$CheckOnly)
$ErrorActionPreference = 'Stop'

function FixtureHash([string]$Dir) {
    $marker = Join-Path $Dir 'qa-voo.sha256'
    $exe = Join-Path $Dir 'TechCraft-Voo.exe'
    $save = Join-Path $Dir 'mundos/qa-voo-bonito/mundo.dvxl'
    foreach ($path in @($marker,$exe,$save)) {
        if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { throw 'Extraia o pacote inteiro.' }
    }
    $hash = (Get-Content -LiteralPath $marker -Raw).Trim()
    if ($hash -notmatch '^[0-9a-fA-F]{64}$' -or (Get-FileHash -LiteralPath $save).Hash -ine $hash) {
        throw 'O mundo da bancada mudou. O jogo nao foi aberto.'
    }
    return $hash
}

function JavaClient([string]$Path) {
    if (-not $Path -or [IO.Path]::GetExtension($Path) -ine '.jar' -or
        -not (Test-Path -LiteralPath $Path -PathType Leaf)) { return }
    try {
        $archive = [IO.Compression.ZipFile]::OpenRead($Path)
        try {
            foreach ($texture in @('stone','dirt','grass_block_top','grass_block_side','sand','gravel','oak_log','oak_leaves','water_still')) {
                $entry = $archive.GetEntry("assets/minecraft/textures/block/$texture.png")
                if ($null -eq $entry -or $entry.Length -lt 8) { return }
                $png = $entry.Open()
                try {
                    foreach ($byte in @(137,80,78,71,13,10,26,10)) { if ($png.ReadByte() -ne $byte) { return } }
                } finally { $png.Dispose() }
            }
        } finally { $archive.Dispose() }
        return (Get-Item -LiteralPath $Path).FullName
    } catch [IO.InvalidDataException] { return } catch [IO.IOException] { return }
}

function Resolve-Java {
    $explicit = JavaClient $env:TECHCRAFT_JAVA_REF
    if ($explicit) { return $explicit }
    $locations = @($env:MINECRAFT_HOME)
    if ($env:APPDATA) { $locations += (Join-Path $env:APPDATA '.minecraft') }
    foreach ($location in $locations) {
        if (-not $location) { continue }
        $vers = Join-Path $location 'versions'
        if (-not (Test-Path -LiteralPath $vers -PathType Container)) { continue }
        $clients = @(Get-ChildItem -LiteralPath $vers -Directory | ForEach-Object {
            $file = Join-Path $_.FullName ($_.Name + '.jar')
            if (Test-Path -LiteralPath $file -PathType Leaf) { Get-Item -LiteralPath $file }
        } | Sort-Object -Property @{Expression={$_.Name -eq '1.21.1.jar'};Descending=$true},@{Expression='LastWriteTimeUtc';Descending=$true})
        foreach ($file in $clients) {
            $known = JavaClient $file.FullName
            if ($known) { return $known }
        }
    }
    Add-Type -AssemblyName System.Windows.Forms
    $dialog = New-Object Windows.Forms.OpenFileDialog
    try {
        $dialog.Title = 'Acer: selecione o JAR do Minecraft Java ja instalado'
        $dialog.Filter = 'Minecraft Java (*.jar)|*.jar'
        if ($dialog.ShowDialog() -eq [Windows.Forms.DialogResult]::OK) { return (JavaClient $dialog.FileName) }
    } finally { $dialog.Dispose() }
}

try {
    $a = Join-Path $PSScriptRoot 'A'
    $b = Join-Path $PSScriptRoot 'B'
    if ((FixtureHash $a) -ine (FixtureHash $b)) { throw 'A e B precisam do mesmo mundo.' }
    if ($CheckOnly) { exit 0 }
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $java = Resolve-Java
    if (-not $java) { throw 'Minecraft Java local nao encontrado. Nenhum mundo foi aberto.' }
    $javaHash = (Get-FileHash -LiteralPath $java).Hash
    $null = New-Item -ItemType Directory -Force -Path (Join-Path $PSScriptRoot 'Resultados')
    $stamp = Get-Date -Format 'yyyyMMdd-HHmmss-fff'
    $results = Join-Path $PSScriptRoot "Resultados/$stamp"
    $null = New-Item -ItemType Directory -Path $results
    $env:TECHCRAFT_JAVA_REF = $java
    $env:TEXTURAS_MINECRAFT = $null
    $env:TECHCRAFT_QA_TERRENO = $null
    $env:TECHCRAFT_QA_CIDADE_STREAMING_ROOT = $null
    $env:TECHCRAFT_QA_PHANTOM_ROOT = $null
    $env:TECHCRAFT_UPDATE_URL = 'off'
    foreach ($variant in @('A','B')) {
        if ((Get-FileHash -LiteralPath $java).Hash -ine $javaHash) { throw 'A instalacao Java mudou entre as duas rodadas.' }
        $dir = Join-Path $PSScriptRoot $variant
        $file = Join-Path $dir "voo-$variant.txt"
        if (Test-Path -LiteralPath $file -PathType Leaf) {
            Move-Item -LiteralPath $file -Destination (Join-Path $results "anterior-$variant.txt")
        }
        Write-Host "Rodada $variant. Deixe a janela em foco; o voo e automatico."
        $env:TECHCRAFT_QA_VOO = $variant
        $game = Start-Process -FilePath (Join-Path $dir 'TechCraft-Voo.exe') -WorkingDirectory $dir -Wait -PassThru
        if ($game.ExitCode -ne 0 -or -not (Test-Path -LiteralPath $file -PathType Leaf)) {
            throw "A rodada $variant foi interrompida. Execute de novo sem alternar de janela."
        }
        Copy-Item -LiteralPath $file -Destination (Join-Path $results "voo-$variant.txt")
    }
    $summary = Join-Path $results 'Resumo-voo.txt'
    $resultA = Get-Content -LiteralPath (Join-Path $results 'voo-A.txt') -Raw
    $resultB = Get-Content -LiteralPath (Join-Path $results 'voo-B.txt') -Raw
    if (($resultA -split '\r?\n')[1] -cne ($resultB -split '\r?\n')[1]) {
        throw 'Os dois voos usaram GPU, apresentacao ou tamanho de janela diferentes. Resultados isolados mantidos.'
    }
    @("Mesmo cliente Java local (SHA256 $javaHash)", $resultA, $resultB) | Set-Content -Encoding utf8 -LiteralPath $summary
    Write-Host "Medicao pronta: Resultados/$stamp/Resumo-voo.txt"
    Start-Process -FilePath notepad.exe -ArgumentList ('"' + $summary + '"')
} catch {
    Write-Host $_.Exception.Message
    exit 1
}
