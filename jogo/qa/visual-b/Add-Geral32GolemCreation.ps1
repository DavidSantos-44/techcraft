# Exclusive G32 native creation scene; generator writes only to a new stage.
. (Join-Path $PSScriptRoot 'Liga-Raiz-Geral.ps1')
function Get-GolemCreationStageFiles {
    @('qa-golem-create-root.txt','mundos/qa-criacao-golem/meta.cfg','mundos/qa-criacao-golem/mundo.dvxl','mundos/qa-criacao-golem/qa-golem-create-world.txt')
}
function Assert-GolemCreationMarkers([string]$Root){
    if([IO.File]::ReadAllText((Join-Path $Root 'qa-golem-create-root.txt')) -cne "TECHCRAFT QA GOLEM CREATE ROOT 1`n" -or
       [IO.File]::ReadAllText((Join-Path $Root 'mundos/qa-criacao-golem/qa-golem-create-world.txt')) -cne "TECHCRAFT QA GOLEM CREATE WORLD 1`n"){throw 'Invalid GQA1 stage marker'}
}
function New-GolemCreationSceneStage([string]$Stage,[string]$Examples){
    $ErrorActionPreference='Stop'
    if(Test-Path -LiteralPath $Stage){throw 'GQA1 stage must be new'}
    $tool=Geral-Real (Join-Path $Examples 'dot_qa_golem_creation.exe') $false
    $out=@(& $tool $Stage);$status=$LASTEXITCODE;$out|Out-Host
    if($status -ne 0 -or -not($out -cmatch '^GOLEM_CREATION_PREPARE_OK seed=910125 T_iron=4 head_inventory=1 stone_inventory=2 ordinary_golem=1 markers=2 native_reopened=1 repair_iron4=1$')){throw 'GQA1 native stage proof'}
    $stageRoot=Geral-Real $Stage $true;$expected=@(Get-GolemCreationStageFiles)
    $all=@(Get-ChildItem -LiteralPath $stageRoot -Recurse -Force)
    if(@($all|Where-Object{$_.Attributes -band [IO.FileAttributes]::ReparsePoint}).Count -ne 0 -or @($all|Where-Object{-not $_.PSIsContainer}).Count -ne 4){throw 'Unexpected GQA1 stage inventory'}
    Assert-GolemCreationMarkers $stageRoot
    $hashes=@{};foreach($rel in $expected){$f=Geral-Real (Join-Path $stageRoot $rel) $false;$hashes[$rel]=(Get-FileHash -LiteralPath $f).Hash.ToLowerInvariant()}
    $rows=@($expected|Sort-Object|ForEach-Object{"$($hashes[$_])  $_"})
    [IO.File]::WriteAllText((Join-Path $stageRoot 'golem-creation-manifest.sha256'),(($rows -join "`n")+"`n"),[Text.UTF8Encoding]::new($false))
    Write-Host 'GQA1_NATIVE_SCENE_STAGE_OK worlds=1 files=4 repair_kit4=1'
    @{Worlds=@('qa-criacao-golem');Hashes=$hashes}
}
function Add-Geral32GolemCreation([string]$OutputRoot,[string]$Stage){
    if($env:GITHUB_ACTIONS -cne 'true'){throw 'GQA1 package staging only CI'}
    $pkg=Geral-Real $OutputRoot $true;$normal=Geral-Real (Join-Path $pkg 'TechCraft-Visual-B.exe') $false
    $m=Geral-Manifest $pkg $normal
    if($m.tipo -cne 'previa-geral-32' -or $m.qa_golem_repair -ne $true -or $null -ne $m.PSObject.Properties['qa_golem_creation'] -or $null -ne $m.PSObject.Properties['golem_creation_manifest_sha256']){throw 'GQA1 requires distinct Geral32 golem repair parent'}
    $target=Geral-Real (Join-Path $pkg 'qa-end-nativo') $true
    $null=Geral-Real (Join-Path $target 'mundos') $true
    if((Get-Content -LiteralPath (Join-Path $target 'atualizador.txt') -Raw).Trim() -cne 'off'){throw 'GQA1 updater must be off'}
    $src=Geral-Real $Stage $true;$paths=@(Get-GolemCreationStageFiles)
    $all=@(Get-ChildItem -LiteralPath $src -Recurse -Force)
    if(@($all|Where-Object{$_.Attributes -band [IO.FileAttributes]::ReparsePoint}).Count -ne 0 -or @($all|Where-Object{-not $_.PSIsContainer}).Count -ne 5){throw 'GQA1 stage malformed'}
    Assert-GolemCreationMarkers $src
    $stat=Geral-Real (Join-Path $src 'golem-creation-manifest.sha256') $false;$statHash=(Get-FileHash -LiteralPath $stat).Hash.ToLowerInvariant()
    $hashes=@{};foreach($row in Get-Content -LiteralPath $stat){if($row -cnotmatch '^([0-9a-f]{64})  (.+)$'){throw 'GQA1 stage hash row'};$hash=$Matches[1];$rel=$Matches[2]
        if($rel -cnotin $paths -or $hashes.ContainsKey($rel)){throw 'GQA1 unexpected/duplicate source path'}
        $f=Geral-Real (Join-Path $src $rel) $false;if((Get-FileHash -LiteralPath $f).Hash.ToLowerInvariant() -cne $hash){throw 'GQA1 source hash changed'};$hashes[$rel]=$hash}
    if($hashes.Count -ne 4){throw 'GQA1 incomplete stage'}
    foreach($rel in @('qa-golem-create-root.txt','mundos/qa-criacao-golem','golem-creation-manifest.sha256')){if(Test-Path -LiteralPath (Join-Path $target $rel)){throw "GQA1 target collision $rel"}}
    $manifest=Join-Path $pkg 'previa-manifesto.json';$original=[IO.File]::ReadAllBytes($manifest)
    $temp=Join-Path $pkg ('previa-manifesto-golem-'+[guid]::NewGuid().ToString('N')+'.tmp')
    $paths+=@('golem-creation-manifest.sha256');$hashes['golem-creation-manifest.sha256']=$statHash
    try{
        $result=@{}
        foreach($rel in $paths){$dst=Join-Path $target $rel;[IO.Directory]::CreateDirectory((Split-Path -Parent $dst))|Out-Null;[IO.File]::Copy((Join-Path $src $rel),$dst,$false)
            $hash=(Get-FileHash -LiteralPath $dst).Hash.ToLowerInvariant();if($hash -cne $hashes[$rel] -or (Get-FileHash -LiteralPath (Join-Path $src $rel)).Hash.ToLowerInvariant() -cne $hashes[$rel]){throw "GQA1 copy mismatch $rel"}
            $result["qa-end-nativo/$rel"]=$hash}
        $m|Add-Member -NotePropertyName qa_golem_creation -NotePropertyValue $true
        $m|Add-Member -NotePropertyName golem_creation_manifest_sha256 -NotePropertyValue $statHash
        $m|ConvertTo-Json -Depth 100|Set-Content -LiteralPath $temp -Encoding utf8;Move-Item -LiteralPath $temp -Destination $manifest -Force
        $id=Geral-Manifest $pkg $normal;if($id.qa_golem_creation -ne $true -or $id.golem_creation_manifest_sha256 -cne $statHash){throw 'GQA1 manifest mismatch'}
    }catch{
        [IO.File]::WriteAllBytes($manifest,$original);Remove-Item -LiteralPath $temp -Force -ErrorAction SilentlyContinue
        foreach($rel in @('qa-golem-create-root.txt','mundos/qa-criacao-golem','golem-creation-manifest.sha256')){Remove-Item -LiteralPath (Join-Path $target $rel) -Force -Recurse -ErrorAction SilentlyContinue}
        throw
    }
    Write-Host 'GERAL32_GOLEM_CREATION_PACKAGE_STAGE_OK files=5 worlds=1 old_root_preserved=1'
    [pscustomobject]@{Files=@($paths|ForEach-Object{"qa-end-nativo/$_"});Hashes=$result;GuideLines=@('T > QA Criação Golem: coloque a cabeça de abóbora no T de ferro; confira se nasce um golem, teste dano e reparo com os lingotes, salve e reabra. A sala anterior QA Reparo Golem permanece separada.')}
}
