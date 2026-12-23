# Future General assembly: independently prepared signed Eye scene only.
# Does not change package identity/count or any Geral25 scene.
function Add-EyeEnderScene([string]$QaRoot,[string]$EyeStage) {
    $ErrorActionPreference='Stop'
    $slug='qa-olhos-do-ender';$rootMarker='qa-eye-ender-root.txt';$roomMarker='qa-eye-ender-world.txt'
    $stage=Get-Item -LiteralPath $EyeStage -Force
    foreach($folder in @($stage.FullName,(Join-Path $stage.FullName 'mundos'),(Join-Path $stage.FullName "mundos/$slug"))){
        $d=Get-Item -LiteralPath $folder -Force
        if(-not $d.PSIsContainer -or ($d.Attributes -band [IO.FileAttributes]::ReparsePoint)){throw "Pasta Eye inválida: $folder"}
    }
    $relative=@($rootMarker,"mundos/$slug/$roomMarker","mundos/$slug/meta.cfg","mundos/$slug/mundo.dvxl")
    $dirs=@(Get-ChildItem -LiteralPath $stage.FullName -Force -Recurse -Directory)
    if($dirs.Count -ne 2 -or @($dirs|Where-Object {$_.Attributes -band [IO.FileAttributes]::ReparsePoint}).Count -ne 0){throw 'Pastas inesperadas na cena Eye'}
    $files=@(Get-ChildItem -LiteralPath $stage.FullName -Force -Recurse -File)
    if($files.Count -ne 4){throw 'Cena Eye precisa de exatamente quatro arquivos'}
    $hashes=@{}
    foreach($r in $relative){
        $f=Get-Item -LiteralPath (Join-Path $stage.FullName $r) -Force
        if($f.PSIsContainer -or ($f.Attributes -band [IO.FileAttributes]::ReparsePoint)){throw "Arquivo Eye inválido: $r"}
        $hashes[$r]=(Get-FileHash -LiteralPath $f.FullName).Hash
    }
    $target=Join-Path $QaRoot "mundos/$slug";$targetMarker=Join-Path $QaRoot $rootMarker
    if((Test-Path -LiteralPath $target) -or (Test-Path -LiteralPath $targetMarker)){throw 'Cena Eye já existe'}
    Copy-Item -LiteralPath (Join-Path $stage.FullName "mundos/$slug") -Destination (Join-Path $QaRoot 'mundos') -Recurse
    Copy-Item -LiteralPath (Join-Path $stage.FullName $rootMarker) -Destination $targetMarker
    foreach($r in $relative){
        if((Get-FileHash -LiteralPath (Join-Path $QaRoot $r)).Hash -cne $hashes[$r] -or
           (Get-FileHash -LiteralPath (Join-Path $stage.FullName $r)).Hash -cne $hashes[$r]){throw "Arquivo Eye mudou: $r"}
    }
    Write-Host 'EYE_SCENE_ASSEMBLED_OK worlds=1 files=4 slug=qa-olhos-do-ender source_unchanged=1'
    return @{Worlds=@($slug);Hashes=$hashes}
}
