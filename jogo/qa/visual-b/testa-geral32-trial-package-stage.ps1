# Actual native stage/copy on a disposable mock package identity; no game launch.
param([Parameter(Mandatory=$true)][string]$Examples,[Parameter(Mandatory=$true)][string]$TempRoot,[Parameter(Mandatory=$true)][string]$SourceCommit)
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot 'Add-Geral32TrialVisual.ps1')
$work=Join-Path $TempRoot ('tc-g32-trial-stage-'+[guid]::NewGuid().ToString('N'))
[IO.Directory]::CreateDirectory($work)|Out-Null
function Snap([string]$p){(@(Get-ChildItem -LiteralPath $p -Recurse -File -Force|Sort-Object FullName|ForEach-Object{[IO.Path]::GetRelativePath($p,$_.FullName)+' '+(Get-FileHash -LiteralPath $_.FullName).Hash}) -join "`n")}
function Require([bool]$ok,[string]$why){if(-not $ok){throw $why}}
function Refuse([scriptblock]$action,[string]$why){$no=$false;try{& $action|Out-Null}catch{$no=$true};Require $no $why}
try{
 $stage=Join-Path $work 'stage';$prep=New-TrialVisualSceneStage $stage $Examples $work
 Require ($prep.Worlds.Count -eq 1 -and $prep.Hashes.Count -eq 4) 'Native stage inventory'
 $stageBefore=Snap $stage
 $pkg=Join-Path $work 'package';$root=Join-Path $pkg 'qa-end-nativo'
 [IO.Directory]::CreateDirectory((Join-Path $root 'mundos/qa-agouro-compartilhado'))|Out-Null
 [IO.File]::WriteAllText((Join-Path $root 'atualizador.txt'),"off`n")
 [IO.File]::WriteAllText((Join-Path $root 'mundos/qa-agouro-compartilhado/mundo.dvxl'),'selector control only')
 $control=Get-FileHash -LiteralPath (Join-Path $root 'mundos/qa-agouro-compartilhado/mundo.dvxl')
 $normal=Join-Path $pkg 'TechCraft-Visual-B.exe'
 [IO.File]::WriteAllBytes($normal,[byte[]](1,2,3,4))
 $id=@{tipo='previa-geral-32';fonte=$SourceCommit;sha256=(Get-FileHash -LiteralPath $normal).Hash.ToLowerInvariant();sha256_qa=('b'*64);qa_omen_app=$true}
 $manifest=Join-Path $pkg 'previa-manifesto.json';$id|ConvertTo-Json|Set-Content -LiteralPath $manifest -Encoding utf8
 $count=@(Get-ChildItem -LiteralPath $pkg -Recurse -File).Count
 $add=Add-Geral32TrialVisual $pkg $stage
 Require ($add.Files.Count -eq 5 -and @(Get-ChildItem -LiteralPath $pkg -Recurse -File).Count -eq ($count+5)) 'Exact five files'
 foreach($rel in $add.Files){Require ((Get-FileHash -LiteralPath (Join-Path $pkg $rel)).Hash.ToLowerInvariant() -ceq $add.Hashes[$rel]) "File SHA $rel"}
 $m=Geral-Manifest $pkg $normal
 Require ($m.qa_trial_visual14 -eq $true -and $m.trial_visual_manifest_sha256 -ceq $add.Hashes['qa-end-nativo/trial-visual-manifest.sha256']) 'Explicit bound static hash'
 $after=Snap $pkg
 Refuse {Add-Geral32TrialVisual $pkg $stage} 'Duplicate assembly accepted';Require ((Snap $pkg) -ceq $after) 'Duplicate changed package'
 Require ((Snap $stage) -ceq $stageBefore) 'Stage source changed'
 Require ((Get-FileHash -LiteralPath $control.Path).Hash -ceq $control.Hash) 'Adjacent control changed'
 Write-Output 'GERAL32_TRIAL_VISUAL_ASSEMBLY_OK added5=1 cap_hash=1 source_unchanged=1 adjacent_unchanged=1 duplicate_refused=1 synthetic_binary=1 package=0'
}finally{Remove-Item -LiteralPath $work -Recurse -Force}
