# So cria arquivos sinteticos de teste fora do pacote.
param([string]$PackageRoot, [switch]$Clock)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.IO.Compression.FileSystem
$root = Join-Path ([IO.Path]::GetTempPath()) ('tc phantom fixture ' + [Guid]::NewGuid().ToString('N'))
[IO.Directory]::CreateDirectory($root) | Out-Null
function Make-Jar([string]$Name, [byte[]]$Png) {
    $file = Join-Path $root ($Name + '.jar')
    $zip = [IO.Compression.ZipFile]::Open($file, 'Create')
    try {
        foreach ($tile in @('stone','dirt','grass_block_top','grass_block_side','sand','gravel','oak_log','oak_leaves','water_still')) {
            $null = $zip.CreateEntry("assets/minecraft/textures/block/$tile.png")
        }
        if ($null -ne $Png) {
            $entry = $zip.CreateEntry('assets/minecraft/textures/entity/phantom.png')
            $stream = $entry.Open()
            try { $stream.Write($Png, 0, $Png.Length) } finally { $stream.Dispose() }
        }
    } finally { $zip.Dispose() }
    return $file
}
function Invoke-Check([string]$Jar, [bool]$Success, [string]$Mode = $launcherMode) {
    $env:TECHCRAFT_JAVA_REF = $Jar
    $cmd = '-NoLogo -NoProfile -ExecutionPolicy Bypass -File "' + (Join-Path $PackageRoot 'Jogar.ps1') + '" ' + $Mode + ' -CheckOnly'
    $child = Start-Process powershell.exe -ArgumentList $cmd -Wait -PassThru -NoNewWindow
    if (($child.ExitCode -eq 0) -ne $Success) { throw "Resultado errado no launcher: $Jar -> $($child.ExitCode)" }
}
$launcherMode = if ($Clock) { '-PhantomClock' } else { '-Phantom' }
$otherMode = if ($Clock) { '-Phantom' } else { '-PhantomClock' }
$slug = if ($Clock) { 'qa-phantom-relogio' } else { 'qa-phantom' }
try {
    # PNG opaco 64x64 de cor lisa, gerado para o teste. Nao e arte da Mojang.
    $opaque = [Convert]::FromBase64String('iVBORw0KGgoAAAANSUhEUgAAAEAAAABACAYAAACqaXHeAAAAmElEQVR4nO3QMREAIBDAsNeCE4ShHWRkoEP2Xmftc382OkBrgA7QGqADtAboAK0BOkBrgA7QGqADtAboAK0BOkBrgA7QGqADtAboAK0BOkBrgA7QGqADtAboAK0BOkBrgA7QGqADtAboAK0BOkBrgA7QGqADtAboAK0BOkBrgA7QGqADtAboAK0BOkBrgA7QGqADtAboAO0BBGDxtDmzbQwAAAAASUVORK5CYII=')
    $saveRoot = $PackageRoot
    if ($Clock) {
        $isolated = Join-Path $PackageRoot 'qa-phantom-relogio'
        if (Test-Path -LiteralPath $isolated -PathType Container) { $saveRoot = $isolated }
    }
    $save = Join-Path $saveRoot "mundos/$slug/mundo.dvxl"
    $hash = (Get-FileHash -LiteralPath $save).Hash
    Invoke-Check (Join-Path $root 'ausente.jar') $false
    Invoke-Check (Make-Jar 'sem-folha' $null) $false
    Invoke-Check (Make-Jar 'folha-invalida' ([byte[]](1,2,3))) $false
    $goodJar = Make-Jar 'folha-valida' $opaque
    Invoke-Check $goodJar $true
    Invoke-Check $goodJar $false $otherMode
    Invoke-Check $goodJar $false '-Phantom -PhantomClock'
    Write-Output "PHANTOM_PREFLIGHT_OK slug=$slug"
    if ((Get-FileHash -LiteralPath $save).Hash -cne $hash) { throw 'O preflight alterou o save.' }
    if (Test-Path -LiteralPath (Join-Path $PackageRoot 'java-local.json')) { throw 'O preflight gravou um pin.' }
} finally {
    Remove-Item -LiteralPath $root -Recurse -Force
}
