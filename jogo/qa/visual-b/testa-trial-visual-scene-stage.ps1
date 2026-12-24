param([string]$Examples,[string]$TempRoot)
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot 'prepare-trial-visual-scene.ps1')
$base=Join-Path (Assert-TrialVisualReal $TempRoot $true).FullName ('tc-trial-visual-contract-'+[guid]::NewGuid().ToString('N'))
[IO.Directory]::CreateDirectory($base)|Out-Null
$stage=Join-Path $base 'stage';$s=New-TrialVisualSceneStage $stage $Examples $base
$root=Join-Path $base 'qa-end-nativo'
[IO.Directory]::CreateDirectory((Join-Path $root 'mundos'))|Out-Null
[IO.File]::WriteAllText((Join-Path $root 'atualizador.txt'),"off`n",[Text.UTF8Encoding]::new($false))
foreach($leaf in @('mundo-livre','mundo-nascentes-piloto','A','B')){
    $bad=Join-Path $base $leaf;[IO.Directory]::CreateDirectory((Join-Path $bad 'mundos'))|Out-Null
    [IO.File]::WriteAllText((Join-Path $bad 'atualizador.txt'),"off`n",[Text.UTF8Encoding]::new($false));$refused=$false
    try{$null=Copy-TrialVisualSceneToT $stage $bad}catch{$refused=$true}
    if(-not $refused -or (Test-Path -LiteralPath (Join-Path $bad 'qa-omen-visual14-root.txt'))){throw "Non-T copy accepted $leaf"}
}
$c=Copy-TrialVisualSceneToT $stage $root
$refused=$false;try{$null=Copy-TrialVisualSceneToT $stage $root}catch{$refused=$true};if(-not $refused){throw 'Duplicate Trial copy accepted'}
$corrupt=Join-Path $base 'corrupt';Copy-Item -LiteralPath $stage -Destination $corrupt -Recurse
[IO.File]::AppendAllText((Join-Path $corrupt 'mundos/qa-agouro-visual-14/mundo.dvxl'),'corrupt')
$other=Join-Path $base 'other/qa-end-nativo';[IO.Directory]::CreateDirectory((Join-Path $other 'mundos'))|Out-Null;[IO.File]::WriteAllText((Join-Path $other 'atualizador.txt'),"off`n",[Text.UTF8Encoding]::new($false))
$refused=$false;try{$null=Copy-TrialVisualSceneToT $corrupt $other}catch{$refused=$true};if(-not $refused -or (Test-Path -LiteralPath (Join-Path $other 'qa-omen-visual14-root.txt'))){throw 'Corrupt Trial stage copied'}
foreach($rel in $s.Hashes.Keys){if((Get-FileHash -LiteralPath (Join-Path $stage $rel) -Algorithm SHA256).Hash.ToLowerInvariant() -cne $s.Hashes[$rel]){throw 'Trial source changed'}}
if((Get-FileHash -LiteralPath (Join-Path $stage 'trial-visual-manifest.sha256') -Algorithm SHA256).Hash.ToLowerInvariant() -cne $c.ManifestSha256){throw 'Trial manifest changed'}
Write-Host 'TRIAL_VISUAL_STAGE_CONTRACT_OK worlds=1 files=4 nonT_refused=4 duplicate_refused=1 corrupt_refused=1 source_unchanged=1'
