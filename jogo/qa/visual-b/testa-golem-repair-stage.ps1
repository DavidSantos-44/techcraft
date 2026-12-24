# Actual generator and copy-only assembly, no executable/package publication.
param([Parameter(Mandatory=$true)][string]$Examples,[Parameter(Mandatory=$true)][string]$TempRoot)
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot 'prepare-golem-repair-scene.ps1')
$work=Join-Path $TempRoot ('tc-golem-stage-contract-'+[guid]::NewGuid().ToString('N'))
[IO.Directory]::CreateDirectory($work)|Out-Null
function Require([bool]$ok,[string]$msg){if(-not $ok){throw $msg}}
function Refuse([scriptblock]$code){$refused=$false;try{& $code|Out-Null}catch{$refused=$true};Require $refused 'Expected refusal'}
try{
    $stage=Join-Path $work 'stage'
    $tool=Join-Path $Examples 'dot_qa_golem_repair.exe'
    $out=@(& $tool $stage);$status=$LASTEXITCODE;$out|Write-Host
    Require ($status -eq 0 -and $out -ccontains 'GOLEM_REPAIR_STAGE_OK seed=910123 golem=1 health=40 iron=4 signed_root=1 signed_world=1 reopened=1 files=4') 'Generator'
    # Rejected generator is a separate process, with explicit exit code.
    # Check every original fixture byte before and after the rejection.
    $before=@(Get-ChildItem -LiteralPath $stage -Recurse -File|Sort-Object FullName|ForEach-Object{
        [IO.Path]::GetRelativePath($stage,$_.FullName)+' '+(Get-FileHash -LiteralPath $_.FullName).Hash
    }) -join "`n"
    $dupOut=Join-Path $work 'duplicate.stdout';$dupErr=Join-Path $work 'duplicate.stderr'
    $dup=Start-Process -FilePath $tool -ArgumentList @(('"' + $stage + '"')) -Wait -PassThru -RedirectStandardOutput $dupOut -RedirectStandardError $dupErr
    Require ($dup.ExitCode -eq 1) 'Overwrite refused with exit1'
    $after=@(Get-ChildItem -LiteralPath $stage -Recurse -File|Sort-Object FullName|ForEach-Object{
        [IO.Path]::GetRelativePath($stage,$_.FullName)+' '+(Get-FileHash -LiteralPath $_.FullName).Hash
    }) -join "`n"
    Require ($before -ceq $after) 'Refused overwrite altered stage bytes'

    $qa=Join-Path $work 'qa-end-nativo'
    [IO.Directory]::CreateDirectory((Join-Path $qa 'mundos/controle'))|Out-Null
    $control=Join-Path $qa 'mundos/controle/mundo.dvxl'
    [IO.File]::WriteAllBytes($control,[byte[]](1,2,3))
    $ctrl=(Get-FileHash -LiteralPath $control).Hash
    $res=Copy-GolemRepairStage $stage $qa
    Require ($res.Worlds.Count -eq 1 -and $res.Worlds[0] -ceq 'qa-reparo-golem' -and $res.Hashes.Count -eq 4) 'Copy contract'
    foreach($p in $res.Hashes.Keys){
        Require ((Get-FileHash -LiteralPath (Join-Path $stage $p)).Hash.ToLowerInvariant() -ceq $res.Hashes[$p]) 'Source changed'
        Require ((Get-FileHash -LiteralPath (Join-Path $qa $p)).Hash.ToLowerInvariant() -ceq $res.Hashes[$p]) 'Copy differs'
    }
    Refuse {Copy-GolemRepairStage $stage $qa}
    Require ((Get-FileHash -LiteralPath $control).Hash -ceq $ctrl) 'Neighbor changed'
    $bad=Join-Path $work 'bad';Copy-Item -LiteralPath $stage -Destination $bad -Recurse
    [IO.File]::WriteAllText((Join-Path $bad 'qa-golem-repair-root.txt'),'TECHCRAFT QA GOLEM REPAIR ROOT 1')
    $q2=Join-Path $work 'other/qa-end-nativo'
    [IO.Directory]::CreateDirectory((Join-Path $q2 'mundos'))|Out-Null
    Refuse {Copy-GolemRepairStage $bad $q2}
    Require (-not(Test-Path -LiteralPath (Join-Path $q2 'mundos/qa-reparo-golem'))) 'Bad marker wrote scene'
    [IO.File]::WriteAllBytes((Join-Path $bad 'qa-golem-repair-root.txt'),[IO.File]::ReadAllBytes((Join-Path $stage 'qa-golem-repair-root.txt')))
    [IO.File]::WriteAllText((Join-Path $bad 'extra.txt'),'x')
    Refuse {Copy-GolemRepairStage $bad $q2}
    Require (-not(Test-Path -LiteralPath (Join-Path $q2 'qa-golem-repair-root.txt'))) 'Extra file wrote marker'
    Write-Output 'GOLEM_REPAIR_STAGE_CONTRACT_OK files=4 worlds=1 refused=4 source_unchanged=1 neighbor_unchanged=1 package=0'
}finally{Remove-Item -LiteralPath $work -Recurse -Force}
