# Independent disposable QA scene stage. This is not a package or launcher.
# The eventual T-only assembler may copy validated scenes from this root.
function New-AstraSceneStage([string]$AstraRoot,[string]$Examples,[string]$TempRoot,[switch]$Pearl,[switch]$Mansion,[switch]$Golem,[switch]$Omen,[switch]$Feather,[switch]$Wolf,[switch]$Rod,[switch]$Snowball) {
    $ErrorActionPreference='Stop'
    if($Mansion -and -not $Pearl){throw 'Geral29 must retain the Pearl stage'}
    if(($Golem -or $Omen -or $Feather -or $Wolf -or $Rod -or $Snowball) -and -not $Mansion){throw 'Additional rooms require the consolidated Geral29 base'}
    if($Rod -and -not $Feather){throw 'Rod requires the independent Feather ICM1 codec stage'}
    if(Test-Path -LiteralPath $AstraRoot){throw 'Astra root already exists; no overwrite'}
    $examplesDir=Get-Item -LiteralPath $Examples -Force
    $tempDir=Get-Item -LiteralPath $TempRoot -Force
    foreach($d in @($examplesDir,$tempDir)){
        if(-not $d.PSIsContainer -or ($d.Attributes -band [IO.FileAttributes]::ReparsePoint)){throw 'Invalid preparer root'}
    }
    $specs=@(
        @{Name='astra_camaras.exe';Slug='qa-camara-da-patina';RootMarker=''},
        @{Name='astra_cidade.exe';Slug='qa-cidade-do-silencio';RootMarker=''},
        @{Name='dot_qa_native_end_procedural.exe';Slug='qa-end-procedural';RootMarker='qa-end-procedural.txt'}
    )
    if($Pearl){$specs+=@(@{Name='qa_pearl_runtime_stage.exe';Slug='qa-pearl-clock';RootMarker='qa-pearl-root.txt';WorldMarker='qa-pearl-world.txt';PreparedRoot=$true;Pearl=$true})}
    if($Mansion){$specs+=@(@{Name='dot_qa_mansion_stage.exe';Slug='qa-mansao-nativa';RootMarker='';Mansion=$true})}
    if($Golem){$specs+=@(@{Name='dot_qa_golem_repair.exe';Slug='qa-reparo-golem';RootMarker='qa-golem-repair-root.txt';WorldMarker='qa-golem-repair-world.txt';Golem=$true})}
    if($Omen){$specs+=@(@{Name='qa_omen_runtime_stage.exe';Slug='qa-agouro-compartilhado';RootMarker='qa-omen-app-root.txt';WorldMarker='qa-omen-app-world.txt';PreparedRoot=$true;Omen=$true})}
    if($Feather){$specs+=@(@{Name='qa_feather_runtime_stage.exe';Slug='qa-feather-falling';RootMarker='qa-feather-root.txt';WorldMarker='qa-feather-room.txt';Feather=$true})}
    if($Wolf){$specs+=@(@{Name='qa_wolf_care_stage.exe';Slug='qa-reparo-armadura-lobo';RootMarker='qa-wolf-repair-root.txt';WorldMarker='qa-wolf-repair-world.txt';Wolf=$true})}
    if($Rod){$specs+=@(@{Name='qa_rod_runtime_stage.exe';Slug='qa-rod-fishing';RootMarker='qa-rod-root.txt';WorldMarker='qa-rod-room.txt';Rod=$true})}
    if($Snowball){$specs+=@(@{Name='qa_snowball_scene.exe';Slug='qa-bola-de-neve';RootMarker='qa-snowball-root.txt';WorldMarker='qa-snowball-world.txt';Snowball=$true})}
    $sources=[System.Collections.Generic.List[object]]::new()
    $hashes=@{}
    foreach($spec in $specs){
        $tool=Get-Item -LiteralPath (Join-Path $examplesDir.FullName $spec.Name) -Force
        if($tool.PSIsContainer -or ($tool.Attributes -band [IO.FileAttributes]::ReparsePoint)){throw "Invalid preparer $($spec.Name)"}
        $src=Join-Path $tempDir.FullName ('tc-astra-scene-'+[guid]::NewGuid().ToString('N'))
        $ignored=@()
        if($spec.PreparedRoot){
            # Pearl preparer accepts only an existing disposable T-shaped
            # root. Its temporary updater/binding are never copied.
            $src=Join-Path $src 'qa-end-nativo'
            [IO.Directory]::CreateDirectory((Join-Path $src 'mundos'))|Out-Null
            [IO.File]::WriteAllText((Join-Path $src 'atualizador.txt'),"off`n",[Text.UTF8Encoding]::new($false))
            [IO.File]::WriteAllText((Join-Path $src 'techcraft-geral-root.txt'),"TECHCRAFT GERAL ROOT 1`nmode=T`n",[Text.UTF8Encoding]::new($false))
            $ignored=@('atualizador.txt','techcraft-geral-root.txt')
        }
        $output=@(& $tool.FullName $src)
        $status=$LASTEXITCODE;$output|Out-Host
        if($status -ne 0){throw "Preparer failed $($spec.Name)"}
        if($spec.Pearl -and $output -cnotcontains 'PEARL_RUNTIME_STAGE_OK seed=910121 source_items=3 new_room=1'){throw 'Pearl stage did not prove one new room'}
        if($spec.Mansion -and -not($output -cmatch '^MANSION_NATIVE_STAGE_OK seed=42 chunks=49 blocks_exact=1 residents=10 fresh_loot=1 spawn=.* slug=qa-mansao-nativa$')){throw 'Mansion stage did not prove native room'}
        if($spec.Golem -and $output -cnotcontains 'GOLEM_REPAIR_STAGE_OK seed=910123 golem=1 health=40 iron=4 signed_root=1 signed_world=1 reopened=1 files=4'){throw 'Golem native stage proof'}
        if($spec.Omen -and $output -cnotcontains 'OMEN_RUNTIME_STAGE_OK seed=1000 bottles=3 milk=3 villagers=4 red_steps=39 blue_steps=94 ladder=84 new_room=1'){throw 'Omen native stage proof'}
        if($spec.Wolf -and $output -cnotcontains 'WOLF_CARE_STAGE_OK seed=910124 native_v88=1 health10=1 armor46=1 food2_1=1 scutes4=1 files=4 new_room=1'){throw 'Wolf native stage proof'}
        if($spec.Snowball -and $output -cnotcontains 'PLAYER_SNOWBALL_SCENE_READY plain=1 room=1 named3=1 files=4 new_room=1'){throw 'Snowball native stage proof'}
        $files=@("mundos/$($spec.Slug)/meta.cfg","mundos/$($spec.Slug)/mundo.dvxl")
        if($spec.RootMarker){$files+=@($spec.RootMarker)}
        if($spec.WorldMarker){$files+=@("mundos/$($spec.Slug)/$($spec.WorldMarker)")}
        if($spec.Feather -or $spec.Rod){
            $kind=if($spec.Feather){'feather'}else{'rod'}
            $proof=if($spec.Feather){'FEATHER_RUNTIME_STAGE_OK seed=291211 boots=4 pearls=16 files=5 new_room=1 copy_manifest=1'}else{'ROD_RUNTIME_STAGE_OK seed=291212 rods=6 reserve=1 pool=1 files=5 new_room=1 copy_manifest=1'}
            if($output -cnotcontains $proof){throw "$kind native stage proof"}
            $files+=@("mundos/$($spec.Slug)/LEIA-TESTE.txt")
            $name="qa-$kind-copy-manifest.json";$ignored+=@($name)
            $fm=Get-Content -LiteralPath (Join-Path $src $name) -Raw|ConvertFrom-Json
            if($fm.schema -ne 1 -or $fm.room -cne $spec.Slug -or @($fm.files).Count -ne 5){throw "$kind copy manifest"}
            $seen=@{}
            foreach($row in $fm.files){
                if($row.path -cnotin $files -or $seen.ContainsKey($row.path) -or $row.sha256 -cnotmatch '^[a-f0-9]{64}$' -or $row.bytes -le 0){throw "$kind unlisted or duplicate copy row"}
                $fp=Get-Item -LiteralPath (Join-Path $src $row.path) -Force
                if($fp.PSIsContainer -or ($fp.Attributes -band [IO.FileAttributes]::ReparsePoint) -or $fp.Length -ne $row.bytes -or
                    (Get-FileHash -LiteralPath $fp.FullName).Hash.ToLowerInvariant() -cne $row.sha256){throw "$kind copy digest/length"}
                $seen[$row.path]=$true
            }
            if($seen.Count -ne $files.Count){throw "$kind copy incomplete"}
        }
        if($spec.PreparedRoot -and ([IO.File]::ReadAllText((Join-Path $src 'atualizador.txt')) -cne "off`n" -or [IO.File]::ReadAllText((Join-Path $src 'techcraft-geral-root.txt')) -cne "TECHCRAFT GERAL ROOT 1`nmode=T`n")){throw 'Pearl preparer altered disposable root'}
        $all=@(Get-ChildItem -LiteralPath $src -Recurse -Force)
        if(@($all|Where-Object { $_.Attributes -band [IO.FileAttributes]::ReparsePoint }).Count -ne 0){throw 'Unexpected symbolic/reparse entry'}
        if(@($all|Where-Object { -not $_.PSIsContainer }).Count -ne ($files.Count+$ignored.Count)){throw "Unexpected file count: $src"}
        foreach($rel in $files){
            $f=Get-Item -LiteralPath (Join-Path $src $rel) -Force
            if($f.PSIsContainer -or ($f.Attributes -band [IO.FileAttributes]::ReparsePoint) -or $f.Length -eq 0){throw "Invalid QA file $rel"}
            if($hashes.ContainsKey($rel)){throw "Duplicate relative path $rel"}
            $hashes[$rel]=(Get-FileHash -LiteralPath $f.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
            $sources.Add(@{Source=$f.FullName;Relative=$rel})
        }
    }
    # Only create the result after all independent preparers completed and
    # exact whitelists were verified. Never copy an unknown local asset.
    New-Item -ItemType Directory -Path $AstraRoot -ErrorAction Stop|Out-Null
    foreach($row in $sources){
        $dst=Join-Path $AstraRoot $row.Relative
        $parent=Split-Path -Parent $dst
        if(-not(Test-Path -LiteralPath $parent)){[IO.Directory]::CreateDirectory($parent)|Out-Null}
        if(Test-Path -LiteralPath $dst){throw "Unexpected target $dst"}
        [IO.File]::Copy($row.Source,$dst,$false)
        if((Get-FileHash -LiteralPath $dst -Algorithm SHA256).Hash.ToLowerInvariant() -cne $hashes[$row.Relative] -or
           (Get-FileHash -LiteralPath $row.Source -Algorithm SHA256).Hash.ToLowerInvariant() -cne $hashes[$row.Relative]){throw "Source/destination SHA mismatch $($row.Relative)"}
    }
    $rootMarker='qa-astra-root.txt'
    $markerPath=Join-Path $AstraRoot $rootMarker
    [IO.File]::WriteAllText($markerPath,"TECHCRAFT QA ASTRA ROOT 1`n",[Text.UTF8Encoding]::new($false))
    $hashes[$rootMarker]=(Get-FileHash -LiteralPath $markerPath -Algorithm SHA256).Hash.ToLowerInvariant()
    $manifest=@($hashes.Keys|Sort-Object|ForEach-Object {"$($hashes[$_])  $_"})
    [IO.File]::WriteAllText((Join-Path $AstraRoot 'astra-manifest.sha256'),(($manifest -join "`n")+"`n"),[Text.UTF8Encoding]::new($false))
    $expectedCount=if($Mansion){14}elseif($Pearl){12}else{8}
    if($Golem){$expectedCount+=4};if($Omen){$expectedCount+=4};if($Feather){$expectedCount+=5};if($Wolf){$expectedCount+=4};if($Rod){$expectedCount+=5};if($Snowball){$expectedCount+=4}
    if($hashes.Count -ne $expectedCount){throw 'Wrong stage file count'}
    Write-Host "ASTRA_SCENE_STAGE_OK worlds=$($specs.Count) files=$expectedCount source_unchanged=1"
    return @{Worlds=@($specs|ForEach-Object {$_.Slug});Hashes=$hashes}
}
