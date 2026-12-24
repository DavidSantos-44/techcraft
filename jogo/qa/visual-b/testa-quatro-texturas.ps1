param([string]$PackageRoot)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression.FileSystem
$root = Join-Path ([IO.Path]::GetTempPath()) ('tc icons ' + [Guid]::NewGuid().ToString('N'))
[void][IO.Directory]::CreateDirectory($root)
function Mock-Jar([string]$name, [bool]$good) {
    $path = Join-Path $root ($name + '.jar')
    $z = [IO.Compression.ZipFile]::Open($path, 'Create')
    $png = [Convert]::FromBase64String('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGMQjSj9DwADShHiVJw9hQAAAABJRU5ErkJggg==')
    try {
        foreach ($tile in @('stone','dirt','grass_block_top','grass_block_side','sand','gravel','oak_log','oak_leaves','water_still')) {
            [void]$z.CreateEntry("assets/minecraft/textures/block/$tile.png")
        }
        foreach ($resource in @('gui/container/inventory','block/oak_log_top','block/dark_oak_log','block/dark_oak_log_top','block/pumpkin_top','block/smooth_stone','block/smooth_stone_slab_side','block/furnace_front','block/furnace_side','block/smoker_front','block/smoker_side','block/smoker_bottom','block/furnace_front_on','block/smoker_front_on','item/oak_door')) {
            $entry = $z.CreateEntry("assets/minecraft/textures/$resource.png")
            $stream = $entry.Open()
            try {
                if ($good -or $resource -ne 'block/oak_log_top') { $stream.Write($png,0,$png.Length) }
                else { $stream.WriteByte(7) }
            } finally { $stream.Dispose() }
        }
    } finally { $z.Dispose() }
    return $path
}
function Invoke-Check([string]$Jar, [bool]$Pass) {
    $env:TECHCRAFT_JAVA_REF = $Jar
    $arg = '-NoProfile -ExecutionPolicy Bypass -File "' + (Join-Path $PackageRoot 'Jogar-quatro-texturas.ps1') + '" -CheckOnly'
    $child = Start-Process powershell.exe -ArgumentList $arg -Wait -PassThru -NoNewWindow
    if (($child.ExitCode -eq 0) -ne $Pass) { throw "Resultado incorreto: $Jar" }
}
try {
    $save = Join-Path $PackageRoot 'mundos/qa-texturas-no-mundo/mundo.dvxl'
    $creative = Join-Path $PackageRoot 'mundos/qa-texturas-no-criativo/mundo.dvxl'
    $hash = (Get-FileHash -LiteralPath $save).Hash
    $creativeHash = (Get-FileHash -LiteralPath $creative).Hash
    Invoke-Check (Join-Path $root 'ausente.jar') $false
    Invoke-Check (Mock-Jar 'ruim' $false) $false
    Invoke-Check (Mock-Jar 'sintetico' $true) $true
    if ((Get-FileHash -LiteralPath $save).Hash -cne $hash) { throw 'O launcher alterou o mundo.' }
    if ((Get-FileHash -LiteralPath $creative).Hash -cne $creativeHash) { throw 'O launcher alterou o Criativo.' }
    if (Test-Path -LiteralPath (Join-Path $PackageRoot 'java-local.json')) { throw 'O preflight gravou a referencia.' }
} finally {
    Remove-Item -LiteralPath $root -Recurse -Force
}
