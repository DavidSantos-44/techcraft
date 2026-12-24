# Independent stage/copy contract for the proved level-I TrialVisual T scene.
# No package, executable, launcher or personal save is modified here.
function Get-TrialVisualSceneFiles {
    @('qa-omen-visual14-root.txt','mundos/qa-agouro-visual-14/meta.cfg','mundos/qa-agouro-visual-14/mundo.dvxl','mundos/qa-agouro-visual-14/qa-omen-visual14-world.txt')
}
function Assert-TrialVisualReal([string]$Path,[bool]$Directory) {
    $f=Get-Item -LiteralPath $Path -Force -ErrorAction Stop
    if($f.PSIsContainer -ne $Directory -or ($f.Attributes -band [IO.FileAttributes]::ReparsePoint)){throw "Invalid TrialVisual path $Path"}
    $f
}
function Assert-TrialVisualMarkers([string]$Root) {
    if([IO.File]::ReadAllText((Join-Path $Root 'qa-omen-visual14-root.txt')) -cne "TECHCRAFT QA OMEN VISUAL14 ROOT 1`n" -or
       [IO.File]::ReadAllText((Join-Path $Root 'mundos/qa-agouro-visual-14/qa-omen-visual14-world.txt')) -cne "TECHCRAFT QA OMEN VISUAL14 WORLD 1`n"){throw 'Invalid TrialVisual root/world marker'}
}
function New-TrialVisualSceneStage([string]$TrialVisualStage,[string]$Examples,[string]$TempRoot) {
    $ErrorActionPreference='Stop'
    if(Test-Path -LiteralPath $TrialVisualStage){throw 'TrialVisual stage already exists; no overwrite'}
    $examplesDir=Assert-TrialVisualReal $Examples $true;$tempDir=Assert-TrialVisualReal $TempRoot $true
    $tool=Assert-TrialVisualReal (Join-Path $examplesDir.FullName 'qa_trial_visual_runtime_stage.exe') $false
    $src=Join-Path $tempDir.FullName ('tc-trial-visual-stage-'+[guid]::NewGuid().ToString('N')+'/qa-end-nativo')
    [IO.Directory]::CreateDirectory((Join-Path $src 'mundos'))|Out-Null
    [IO.File]::WriteAllText((Join-Path $src 'atualizador.txt'),"off`n",[Text.UTF8Encoding]::new($false))
    [IO.File]::WriteAllText((Join-Path $src 'techcraft-geral-root.txt'),"TECHCRAFT GERAL ROOT 1`nmode=T`n",[Text.UTF8Encoding]::new($false))
    $out=@(& $tool.FullName $src);$status=$LASTEXITCODE;$out|Out-Host
    if($status -ne 0 -or -not($out -cmatch '^TRIAL_VISUAL_RUNTIME_STAGE_OK seed=1000 bottles=3 milk=3 villagers=[1-9][0-9]* red_steps=[0-9]+ blue_steps=[0-9]+ ladder=[0-9]+ new_room=1 stone=16 glass=16 ordinary_keys=2 ominous_keys=2$')){throw 'TrialVisual preparer proof absent'}
    $files=@(Get-TrialVisualSceneFiles);$all=@(Get-ChildItem -LiteralPath $src -Recurse -Force)
    if(@($all|Where-Object{$_.Attributes -band [IO.FileAttributes]::ReparsePoint}).Count -ne 0 -or @($all|Where-Object{-not $_.PSIsContainer}).Count -ne 6){throw 'Unexpected TrialVisual source entries'}
    if([IO.File]::ReadAllText((Join-Path $src 'atualizador.txt')) -cne "off`n" -or [IO.File]::ReadAllText((Join-Path $src 'techcraft-geral-root.txt')) -cne "TECHCRAFT GERAL ROOT 1`nmode=T`n"){throw 'Preparer changed source identity'}
    Assert-TrialVisualMarkers $src
    $hashes=@{};foreach($rel in $files){$f=Assert-TrialVisualReal (Join-Path $src $rel) $false;if($f.Length -eq 0){throw 'Empty TrialVisual file'};$hashes[$rel]=(Get-FileHash -LiteralPath $f.FullName -Algorithm SHA256).Hash.ToLowerInvariant()}
    # Nothing is created until all source files have an exact whitelist and markers.
    New-Item -ItemType Directory -Path $TrialVisualStage -ErrorAction Stop|Out-Null
    foreach($rel in $files){$dst=Join-Path $TrialVisualStage $rel;[IO.Directory]::CreateDirectory((Split-Path -Parent $dst))|Out-Null;[IO.File]::Copy((Join-Path $src $rel),$dst,$false)
        if((Get-FileHash -LiteralPath $dst -Algorithm SHA256).Hash.ToLowerInvariant() -cne $hashes[$rel] -or (Get-FileHash -LiteralPath (Join-Path $src $rel) -Algorithm SHA256).Hash.ToLowerInvariant() -cne $hashes[$rel]){throw "TrialVisual SHA mismatch $rel"}}
    $rows=@($files|Sort-Object|ForEach-Object{"$($hashes[$_])  $_"})
    [IO.File]::WriteAllText((Join-Path $TrialVisualStage 'trial-visual-manifest.sha256'),(($rows -join "`n")+"`n"),[Text.UTF8Encoding]::new($false))
    Write-Host 'TRIAL_VISUAL_SCENE_STAGE_OK worlds=1 files=4 source_unchanged=1'
    @{Worlds=@('qa-agouro-visual-14');Hashes=$hashes}
}
function Copy-TrialVisualSceneToT([string]$TrialVisualStage,[string]$TargetRoot) {
    $ErrorActionPreference='Stop'
    $stage=Assert-TrialVisualReal $TrialVisualStage $true;$target=Assert-TrialVisualReal $TargetRoot $true
    if($target.Name -cne 'qa-end-nativo'){throw 'TrialVisual may only be assembled into T root'}
    $null=Assert-TrialVisualReal (Join-Path $target.FullName 'mundos') $true;$updater=Assert-TrialVisualReal (Join-Path $target.FullName 'atualizador.txt') $false
    if([IO.File]::ReadAllText($updater.FullName).Trim() -cne 'off'){throw 'Target updater must be off'}
    # Assembler runs before launcher binding. If it already exists it must
    # be an ordinary file with explicit T mode; never forge that binding.
    $binding=Join-Path $target.FullName 'techcraft-geral-root.txt'
    if(Test-Path -LiteralPath $binding){$null=Assert-TrialVisualReal $binding $false;if([IO.File]::ReadAllText($binding) -cnotmatch '(?m)^mode=T\r?$'){throw 'Non-T target binding'}}
    $expected=@(Get-TrialVisualSceneFiles);$manifest=Assert-TrialVisualReal (Join-Path $stage.FullName 'trial-visual-manifest.sha256') $false
    $all=@(Get-ChildItem -LiteralPath $stage.FullName -Recurse -Force)
    if(@($all|Where-Object{$_.Attributes -band [IO.FileAttributes]::ReparsePoint}).Count -ne 0 -or @($all|Where-Object{-not $_.PSIsContainer}).Count -ne 5){throw 'Unexpected TrialVisual stage entries'}
    Assert-TrialVisualMarkers $stage.FullName
    $hashes=@{};foreach($row in Get-Content -LiteralPath $manifest.FullName){
        if($row -cnotmatch '^([0-9a-f]{64})  (.+)$'){throw 'Invalid TrialVisual manifest row'};$hash=$Matches[1];$rel=$Matches[2]
        if($rel -cnotin $expected -or $hashes.ContainsKey($rel)){throw 'Unlisted/duplicate TrialVisual path'}
        $src=Assert-TrialVisualReal (Join-Path $stage.FullName $rel) $false;if((Get-FileHash -LiteralPath $src.FullName -Algorithm SHA256).Hash.ToLowerInvariant() -cne $hash){throw "TrialVisual source changed $rel"};$hashes[$rel]=$hash
    }
    if($hashes.Count -ne 4){throw 'Incomplete TrialVisual manifest'}
    foreach($rel in @('qa-omen-visual14-root.txt','mundos/qa-agouro-visual-14','trial-visual-manifest.sha256')){if(Test-Path -LiteralPath (Join-Path $target.FullName $rel)){throw "TrialVisual target collision $rel"}}
    $manifestHash=(Get-FileHash -LiteralPath $manifest.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    foreach($rel in $expected){$dst=Join-Path $target.FullName $rel;[IO.Directory]::CreateDirectory((Split-Path -Parent $dst))|Out-Null;[IO.File]::Copy((Join-Path $stage.FullName $rel),$dst,$false)
        if((Get-FileHash -LiteralPath $dst -Algorithm SHA256).Hash.ToLowerInvariant() -cne $hashes[$rel] -or (Get-FileHash -LiteralPath (Join-Path $stage.FullName $rel) -Algorithm SHA256).Hash.ToLowerInvariant() -cne $hashes[$rel]){throw "TrialVisual copy SHA mismatch $rel"}}
    [IO.File]::Copy($manifest.FullName,(Join-Path $target.FullName 'trial-visual-manifest.sha256'),$false)
    if((Get-FileHash -LiteralPath (Join-Path $target.FullName 'trial-visual-manifest.sha256') -Algorithm SHA256).Hash.ToLowerInvariant() -cne $manifestHash -or (Get-FileHash -LiteralPath $manifest.FullName -Algorithm SHA256).Hash.ToLowerInvariant() -cne $manifestHash){throw 'TrialVisual manifest copy mismatch'}
    Write-Host 'TRIAL_VISUAL_SCENE_T_COPY_OK worlds=1 files=4 source_unchanged=1 T_only=1'
    @{Worlds=@('qa-agouro-visual-14');Hashes=$hashes;ManifestSha256=$manifestHash}
}
