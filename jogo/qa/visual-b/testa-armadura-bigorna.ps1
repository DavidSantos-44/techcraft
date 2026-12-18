param([string]$PackageRoot)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression.FileSystem
$root = Join-Path ([IO.Path]::GetTempPath()) ('tc armadura ' + [Guid]::NewGuid().ToString('N'))
[void][IO.Directory]::CreateDirectory($root)
function Mock-Jar([string]$name, [string]$layout) {
    $path = Join-Path $root ($name + '.jar')
    $z = [IO.Compression.ZipFile]::Open($path, 'Create')
    $png = [Convert]::FromBase64String('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGMQjSj9DwADShHiVJw9hQAAAABJRU5ErkJggg==')
    try {
        foreach ($tile in @('stone','dirt','grass_block_top','grass_block_side','sand','gravel','oak_log','oak_leaves','water_still')) {
            [void]$z.CreateEntry("assets/minecraft/textures/block/$tile.png")
        }
        $resources = @('gui/container/inventory','gui/container/anvil','item/enchanted_book','entity/player/wide/steve')
        if ($layout -eq 'moderno') {
            $resources += @('entity/equipment/humanoid/iron','entity/equipment/humanoid_leggings/iron')
        } elseif ($layout -eq 'classico') {
            $resources += @('models/armor/iron_layer_1','models/armor/iron_layer_2')
        }
        foreach ($resource in $resources) {
            $entry = $z.CreateEntry("assets/minecraft/textures/$resource.png")
            $stream = $entry.Open()
            try { $stream.Write($png,0,$png.Length) } finally { $stream.Dispose() }
        }
    } finally { $z.Dispose() }
    return $path
}
function Invoke-Check([string]$Jar, [bool]$Pass) {
    $env:TECHCRAFT_JAVA_REF = $Jar
    $arg = '-NoProfile -ExecutionPolicy Bypass -File "' + (Join-Path $PackageRoot 'Jogar-armadura-bigorna.ps1') + '" -CheckOnly'
    $child = Start-Process powershell.exe -ArgumentList $arg -Wait -PassThru -NoNewWindow
    if (($child.ExitCode -eq 0) -ne $Pass) { throw "Resultado incorreto: $Jar" }
}
try {
    $save = Join-Path $PackageRoot 'mundos/qa-armadura-e-bigorna/mundo.dvxl'
    $hash = (Get-FileHash -LiteralPath $save).Hash
    Invoke-Check (Join-Path $root 'ausente.jar') $false
    Invoke-Check (Mock-Jar 'ruim' 'sem-armadura') $false
    Invoke-Check (Mock-Jar 'sintetico-classico' 'classico') $true
    Invoke-Check (Mock-Jar 'sintetico-moderno' 'moderno') $true
    if ((Get-FileHash -LiteralPath $save).Hash -cne $hash) { throw 'O launcher alterou o mundo.' }
    if (Test-Path -LiteralPath (Join-Path $PackageRoot 'java-local.json')) { throw 'O preflight gravou a referencia.' }
} finally {
    Remove-Item -LiteralPath $root -Recurse -Force
}
