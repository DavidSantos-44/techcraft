# Independent stage/copy contract for the proved level-I Omen T scene.
# No package, executable, launcher or personal save is modified here.
function Get-OmenSceneFiles {
    @('qa-omen-app-root.txt','mundos/qa-agouro-compartilhado/meta.cfg','mundos/qa-agouro-compartilhado/mundo.dvxl','mundos/qa-agouro-compartilhado/qa-omen-app-world.txt')
}
function Assert-OmenReal([string]$Path,[bool]$Directory) {
    $f=Get-Item -LiteralPath $Path -Force -ErrorAction Stop
    if($f.PSIsContainer -ne $Directory -or ($f.Attributes -band [IO.FileAttributes]::ReparsePoint)){throw "Invalid Omen path $Path"}
    $f
}
function Assert-OmenMarkers([string]$Root) {
    if([IO.File]::ReadAllText((Join-Path $Root 'qa-omen-app-root.txt')) -cne "TECHCRAFT QA OMEN APP ROOT 1`n" -or
       [IO.File]::ReadAllText((Join-Path $Root 'mundos/qa-agouro-compartilhado/qa-omen-app-world.txt')) -cne "TECHCRAFT QA OMEN APP WORLD 1`n"){throw 'Invalid Omen root/world marker'}
}
function New-OmenSceneStage([string]$OmenStage,[string]$Examples,[string]$TempRoot) {
    $ErrorActionPreference='Stop'
    if(Test-Path -LiteralPath $OmenStage){throw 'Omen stage already exists; no overwrite'}
    $examplesDir=Assert-OmenReal $Examples $true;$tempDir=Assert-OmenReal $TempRoot $true
    $tool=Assert-OmenReal (Join-Path $examplesDir.FullName 'qa_omen_runtime_stage.exe') $false
    $src=Join-Path $tempDir.FullName ('tc-omen-stage-'+[guid]::NewGuid().ToString('N')+'/qa-end-nativo')
    [IO.Directory]::CreateDirectory((Join-Path $src 'mundos'))|Out-Null
    [IO.File]::WriteAllText((Join-Path $src 'atualizador.txt'),"off`n",[Text.UTF8Encoding]::new($false))
    [IO.File]::WriteAllText((Join-Path $src 'techcraft-geral-root.txt'),"TECHCRAFT GERAL ROOT 1`nmode=T`n",[Text.UTF8Encoding]::new($false))
    $out=@(& $tool.FullName $src);$status=$LASTEXITCODE;$out|Out-Host
    if($status -ne 0 -or -not($out -cmatch '^OMEN_RUNTIME_STAGE_OK seed=1000 bottles=3 milk=3 villagers=[1-9][0-9]* red_steps=[0-9]+ blue_steps=[0-9]+ ladder=[0-9]+ new_room=1$')){throw 'Omen preparer proof absent'}
    $files=@(Get-OmenSceneFiles);$all=@(Get-ChildItem -LiteralPath $src -Recurse -Force)
    if(@($all|Where-Object{$_.Attributes -band [IO.FileAttributes]::ReparsePoint}).Count -ne 0 -or @($all|Where-Object{-not $_.PSIsContainer}).Count -ne 6){throw 'Unexpected Omen source entries'}
    if([IO.File]::ReadAllText((Join-Path $src 'atualizador.txt')) -cne "off`n" -or [IO.File]::ReadAllText((Join-Path $src 'techcraft-geral-root.txt')) -cne "TECHCRAFT GERAL ROOT 1`nmode=T`n"){throw 'Preparer changed source identity'}
    Assert-OmenMarkers $src
    $hashes=@{};foreach($rel in $files){$f=Assert-OmenReal (Join-Path $src $rel) $false;if($f.Length -eq 0){throw 'Empty Omen file'};$hashes[$rel]=(Get-FileHash -LiteralPath $f.FullName -Algorithm SHA256).Hash.ToLowerInvariant()}
    # Nothing is created until all source files have an exact whitelist and markers.
    New-Item -ItemType Directory -Path $OmenStage -ErrorAction Stop|Out-Null
    foreach($rel in $files){$dst=Join-Path $OmenStage $rel;[IO.Directory]::CreateDirectory((Split-Path -Parent $dst))|Out-Null;[IO.File]::Copy((Join-Path $src $rel),$dst,$false)
        if((Get-FileHash -LiteralPath $dst -Algorithm SHA256).Hash.ToLowerInvariant() -cne $hashes[$rel] -or (Get-FileHash -LiteralPath (Join-Path $src $rel) -Algorithm SHA256).Hash.ToLowerInvariant() -cne $hashes[$rel]){throw "Omen SHA mismatch $rel"}}
    $rows=@($files|Sort-Object|ForEach-Object{"$($hashes[$_])  $_"})
    [IO.File]::WriteAllText((Join-Path $OmenStage 'omen-manifest.sha256'),(($rows -join "`n")+"`n"),[Text.UTF8Encoding]::new($false))
    Write-Host 'OMEN_SCENE_STAGE_OK worlds=1 files=4 source_unchanged=1'
    @{Worlds=@('qa-agouro-compartilhado');Hashes=$hashes}
}
function Copy-OmenSceneToT([string]$OmenStage,[string]$TargetRoot) {
    $ErrorActionPreference='Stop'
    $stage=Assert-OmenReal $OmenStage $true;$target=Assert-OmenReal $TargetRoot $true
    if($target.Name -cne 'qa-end-nativo'){throw 'Omen may only be assembled into T root'}
    $null=Assert-OmenReal (Join-Path $target.FullName 'mundos') $true;$updater=Assert-OmenReal (Join-Path $target.FullName 'atualizador.txt') $false
    if([IO.File]::ReadAllText($updater.FullName).Trim() -cne 'off'){throw 'Target updater must be off'}
    # Assembler runs before launcher binding. If it already exists it must
    # be an ordinary file with explicit T mode; never forge that binding.
    $binding=Join-Path $target.FullName 'techcraft-geral-root.txt'
    if(Test-Path -LiteralPath $binding){$null=Assert-OmenReal $binding $false;if([IO.File]::ReadAllText($binding) -cnotmatch '(?m)^mode=T\r?$'){throw 'Non-T target binding'}}
    $expected=@(Get-OmenSceneFiles);$manifest=Assert-OmenReal (Join-Path $stage.FullName 'omen-manifest.sha256') $false
    $all=@(Get-ChildItem -LiteralPath $stage.FullName -Recurse -Force)
    if(@($all|Where-Object{$_.Attributes -band [IO.FileAttributes]::ReparsePoint}).Count -ne 0 -or @($all|Where-Object{-not $_.PSIsContainer}).Count -ne 5){throw 'Unexpected Omen stage entries'}
    Assert-OmenMarkers $stage.FullName
    $hashes=@{};foreach($row in Get-Content -LiteralPath $manifest.FullName){
        if($row -cnotmatch '^([0-9a-f]{64})  (.+)$'){throw 'Invalid Omen manifest row'};$hash=$Matches[1];$rel=$Matches[2]
        if($rel -cnotin $expected -or $hashes.ContainsKey($rel)){throw 'Unlisted/duplicate Omen path'}
        $src=Assert-OmenReal (Join-Path $stage.FullName $rel) $false;if((Get-FileHash -LiteralPath $src.FullName -Algorithm SHA256).Hash.ToLowerInvariant() -cne $hash){throw "Omen source changed $rel"};$hashes[$rel]=$hash
    }
    if($hashes.Count -ne 4){throw 'Incomplete Omen manifest'}
    foreach($rel in @('qa-omen-app-root.txt','mundos/qa-agouro-compartilhado','omen-manifest.sha256')){if(Test-Path -LiteralPath (Join-Path $target.FullName $rel)){throw "Omen target collision $rel"}}
    $manifestHash=(Get-FileHash -LiteralPath $manifest.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    foreach($rel in $expected){$dst=Join-Path $target.FullName $rel;[IO.Directory]::CreateDirectory((Split-Path -Parent $dst))|Out-Null;[IO.File]::Copy((Join-Path $stage.FullName $rel),$dst,$false)
        if((Get-FileHash -LiteralPath $dst -Algorithm SHA256).Hash.ToLowerInvariant() -cne $hashes[$rel] -or (Get-FileHash -LiteralPath (Join-Path $stage.FullName $rel) -Algorithm SHA256).Hash.ToLowerInvariant() -cne $hashes[$rel]){throw "Omen copy SHA mismatch $rel"}}
    [IO.File]::Copy($manifest.FullName,(Join-Path $target.FullName 'omen-manifest.sha256'),$false)
    if((Get-FileHash -LiteralPath (Join-Path $target.FullName 'omen-manifest.sha256') -Algorithm SHA256).Hash.ToLowerInvariant() -cne $manifestHash -or (Get-FileHash -LiteralPath $manifest.FullName -Algorithm SHA256).Hash.ToLowerInvariant() -cne $manifestHash){throw 'Omen manifest copy mismatch'}
    Write-Host 'OMEN_SCENE_T_COPY_OK worlds=1 files=4 source_unchanged=1 T_only=1'
    @{Worlds=@('qa-agouro-compartilhado');Hashes=$hashes;ManifestSha256=$manifestHash}
}
