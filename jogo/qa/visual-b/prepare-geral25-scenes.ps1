# Magic is prepared by a disposable generator; V111 scene is prepared
# by a test-only binary (no preparer bypass in the distributed game).
# Both have exact file lists and preserve SHA-256 across assembly.
function Add-Geral25Scenes([string]$QaRoot,[string]$Examples,[string]$TempRoot,[string]$RedstoneStage) {
    $errorActionPreference='Stop'
    $magicStage=Join-Path $TempRoot ('tc-geral25-magic-'+[guid]::NewGuid().ToString('N'))
    $tool=Get-Item -LiteralPath (Join-Path $Examples 'dot_qa_magic_combat.exe') -Force
    if($tool.PSIsContainer -or ($tool.Attributes -band [IO.FileAttributes]::ReparsePoint)){throw 'Preparador de magia inválido.'}
    $out=@(& $tool.FullName $magicStage);$status=$LASTEXITCODE;$out | Write-Host
    if($status -ne 0 -or $out -cnotcontains 'MAGIC_QA_PREPARE_OK signature=1 witch=1 potions=8 armor=1 reopens=1 signed_root=1 signed_world=1'){throw 'Cena mágica não verificada.'}
    $scenes=@(
        @{Stage=$magicStage;Slug='qa-janela-de-dano-magico';RootMarker='qa-magic-root.txt';WorldMarker='qa-magic-world.txt'},
        @{Stage=$RedstoneStage;Slug='qa-bloco-redstone';RootMarker='qa-redstone-block-root.txt';WorldMarker=''}
    )
    $worlds=@();$hashes=@{}
    foreach($spec in $scenes){
        $stage=(Get-Item -LiteralPath $spec.Stage -Force)
        if(-not $stage.PSIsContainer -or ($stage.Attributes -band [IO.FileAttributes]::ReparsePoint)){throw 'Stage Geral25 inválido.'}
        $slug=$spec.Slug
        $target=Join-Path $QaRoot "mundos/$slug"
        $rootMarker=Join-Path $QaRoot $spec.RootMarker
        if((Test-Path -LiteralPath $target) -or (Test-Path -LiteralPath $rootMarker)){throw "Cena ou marker já existe: $slug"}
        $relative=@("mundos/$slug/meta.cfg","mundos/$slug/mundo.dvxl",$spec.RootMarker)
        if($spec.WorldMarker){$relative+=@("mundos/$slug/"+$spec.WorldMarker)}
        $files=@(Get-ChildItem -LiteralPath $stage.FullName -Force -Recurse -File)
        if($files.Count -ne $relative.Count){throw "Arquivos inesperados na cena $slug"}
        foreach($r in $relative){
            $f=Get-Item -LiteralPath (Join-Path $stage.FullName $r) -Force
            if($f.PSIsContainer -or ($f.Attributes -band [IO.FileAttributes]::ReparsePoint)){throw "Arquivo QA inválido: $r"}
            $hashes[$r]=(Get-FileHash -LiteralPath $f.FullName).Hash
        }
        $room=Get-Item -LiteralPath (Join-Path $stage.FullName "mundos/$slug") -Force
        if(-not $room.PSIsContainer -or ($room.Attributes -band [IO.FileAttributes]::ReparsePoint)){throw 'Pasta de cena inválida.'}
        Copy-Item -LiteralPath $room.FullName -Destination (Join-Path $QaRoot 'mundos') -Recurse
        Copy-Item -LiteralPath (Join-Path $stage.FullName $spec.RootMarker) -Destination $rootMarker
        foreach($r in $relative){
            if((Get-FileHash -LiteralPath (Join-Path $QaRoot $r)).Hash -cne $hashes[$r] -or
               (Get-FileHash -LiteralPath (Join-Path $stage.FullName $r)).Hash -cne $hashes[$r]){throw "Arquivo mudou: $r"}
        }
        # Prepared redstone source was purpose-built for this disposable
        # assembly. No personal folders are accepted by the CI caller.
        $worlds+=$slug
    }
    Write-Host "GENERAL25_SCENES_ASSEMBLED_OK worlds=$($worlds.Count) files=$($hashes.Count) source_unchanged=1"
    return @{Worlds=$worlds;Hashes=$hashes}
}
