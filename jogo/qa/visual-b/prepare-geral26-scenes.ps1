# V113 is an explicit opt-in source built by a test-only preparer.
function Add-LavaV113Scene([string]$QaRoot,[string]$LavaStage) {
    $errorActionPreference='Stop'
    $stage=Get-Item -LiteralPath $LavaStage -Force
    if(-not $stage.PSIsContainer -or ($stage.Attributes -band [IO.FileAttributes]::ReparsePoint)){throw 'Stage V113 inválido.'}
    $spec=@{Slug='qa-lava-nether-v113';RootMarker='qa-lava-v113-root.txt';WorldMarker='qa-lava-v113-world.txt'}
    $slug=$spec.Slug
    $target=Join-Path $QaRoot "mundos/$slug"
    $marker=Join-Path $QaRoot $spec.RootMarker
    if((Test-Path -LiteralPath $target) -or (Test-Path -LiteralPath $marker)){throw 'Cena/marker V113 já existem.'}
    $rels=@($spec.RootMarker,"mundos/$slug/meta.cfg","mundos/$slug/mundo.dvxl",("mundos/$slug/"+$spec.WorldMarker))
    $all=@(Get-ChildItem -LiteralPath $stage.FullName -Force -Recurse)
    if(@($all|Where-Object {$_.Attributes -band [IO.FileAttributes]::ReparsePoint}).Count -or @($all|Where-Object {-not $_.PSIsContainer}).Count -ne 4){throw 'Árvore V113 inválida.'}
    $hashes=@{}
    foreach($r in $rels){
        $f=Get-Item -LiteralPath (Join-Path $stage.FullName $r) -Force
        if($f.PSIsContainer -or ($f.Attributes -band [IO.FileAttributes]::ReparsePoint)){throw "Arquivo V113 inválido: $r"}
        $hashes[$r]=(Get-FileHash -LiteralPath $f.FullName -Algorithm SHA256).Hash
    }
    if((Get-Content -LiteralPath (Join-Path $stage.FullName $rels[0]) -Raw).Trim() -cne 'TECHCRAFT QA LAVA V113 ROOT 1' -or
       (Get-Content -LiteralPath (Join-Path $stage.FullName $rels[3]) -Raw).Trim() -cne 'TECHCRAFT QA LAVA V113 WORLD 1'){throw 'Marcadores V113 inválidos.'}
    $header=[IO.File]::OpenRead((Join-Path $stage.FullName $rels[2]))
    try {$head=New-Object byte[] 8;if($header.Read($head,0,8) -ne 8 -or [Text.Encoding]::ASCII.GetString($head,0,4) -cne 'DVXL' -or [BitConverter]::ToUInt32($head,4) -ne 113){throw 'Save V113 inválido.'}}finally{$header.Dispose()}
    $worlds=Get-Item -LiteralPath (Join-Path $QaRoot 'mundos') -Force
    if(-not $worlds.PSIsContainer -or ($worlds.Attributes -band [IO.FileAttributes]::ReparsePoint)){throw 'Destino mundos não é real.'}
    Copy-Item -LiteralPath (Join-Path $stage.FullName "mundos/$slug") -Destination $worlds.FullName -Recurse
    Copy-Item -LiteralPath (Join-Path $stage.FullName $rels[0]) -Destination $marker
    foreach($r in $rels){
        if((Get-FileHash -LiteralPath (Join-Path $QaRoot $r)).Hash -cne $hashes[$r] -or (Get-FileHash -LiteralPath (Join-Path $stage.FullName $r)).Hash -cne $hashes[$r]){throw "V113 mudou: $r"}
    }
    Write-Host 'GENERAL_LAVA_V113_ASSEMBLED_OK worlds=1 files=4 source_unchanged=1'
    return @{Worlds=@($slug);Hashes=$hashes}
}

# Grupo Geral26 explícito; o montador não deve inventar uma cena ausente.
function Add-Geral26Scenes([string]$QaRoot,[string]$LavaStage) {
    if(-not $LavaStage){throw 'Falta o stage V113 do grupo Geral26.'}
    return (Add-LavaV113Scene $QaRoot $LavaStage)
}
