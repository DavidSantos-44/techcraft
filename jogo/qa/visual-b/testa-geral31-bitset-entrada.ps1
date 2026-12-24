# Actual final-package entry, only disposable CI root (never user saves).
param([Parameter(Mandatory=$true)][string]$PackageRoot,[Parameter(Mandatory=$true)][string]$JavaJar,[Parameter(Mandatory=$true)][string]$StonecutterJavaJar)
$ErrorActionPreference='Stop'
$package=(Get-Item -LiteralPath $PackageRoot -Force).FullName
. (Join-Path $package 'Liga-Raiz-Geral.ps1')
Assert-GeralProcessProof $package
$jar=Geral-Real $JavaJar $false
$cjar=Geral-Real $StonecutterJavaJar $false
$launcher=Geral-Real (Join-Path $package 'Jogar-Geral.ps1') $false
$normal=Geral-Real (Join-Path $package 'TechCraft-Visual-B.exe') $false
$m=Geral-Manifest $package $normal
if($m.tipo -cnotin @('previa-geral-31','previa-geral-32') -or $m.qa_mesh_bitset_ab -isnot [bool] -or -not $m.qa_mesh_bitset_ab){throw 'Missing G31 comparator.'}
function MeshParents { @(Get-ChildItem -LiteralPath $package -Directory -Filter 'malha-ab-*'|Sort-Object FullName|ForEach-Object FullName) }
function WorldsSnapshot([string[]]$Exclude=@()) {
    $rows=@()
    foreach($name in @('qa-end-nativo','mundo-livre','mundo-nascentes-piloto','qa-cortador-pedra')){
        $root=Join-Path $package $name;if(Test-Path -LiteralPath (Join-Path $root 'mundos')){$rows+=@("$name "+(Geral-WorldSnapshot $root))}
    }
    foreach($parent in (MeshParents)){if($Exclude -ccontains $parent){continue};foreach($letter in @('A','B')){$r=Join-Path $parent $letter;if(Test-Path -LiteralPath (Join-Path $r 'mundos')){$rows+=@("$r "+(Geral-WorldSnapshot $r))}}}
    return ($rows -join "`n")
}
$env:TECHCRAFT_JAVA_REF=$jar
$beforeParents=@(MeshParents);$before=WorldsSnapshot
$pre=@(& powershell.exe -NoProfile -ExecutionPolicy Bypass -File $launcher -MalhaBitsetAB -CheckOnly)
$status=$LASTEXITCODE;$pre|Write-Output
if($status -ne 0 -or -not($pre -ccontains 'GENERAL_MESH_BITSET_AB_PREFLIGHT_OK') -or (WorldsSnapshot) -cne $before -or @(MeshParents).Count -ne $beforeParents.Count){throw 'Bitset preflight mutated package.'}
$pair=@(& powershell.exe -NoProfile -ExecutionPolicy Bypass -File $launcher -MalhaBitsetAB -ProvarProcesso)
$status=$LASTEXITCODE;$pair|Write-Output
if($status -ne 0 -or -not($pair -ccontains 'MESH_BITSET_PAIR_PROCESS_OK roots=2 enabled=1 disabled=1 writes=0')){throw 'B entry refused'}
$new=@(MeshParents|Where-Object {$beforeParents -cnotcontains $_})
if($new.Count -ne 2){throw 'B must create exactly 2 independent parents.'}
if((WorldsSnapshot -Exclude $new) -cne $before){throw 'B touched previous T/N/S/C/M saves.'}
$roots=@($new|ForEach-Object{Join-Path $_ 'B'})
$saves=@($roots|ForEach-Object{Get-ChildItem -LiteralPath (Join-Path $_ 'mundos') -Recurse -File -Filter 'mundo.dvxl'})
if($saves.Count -ne 2 -or (Get-FileHash -LiteralPath $saves[0].FullName).Hash -cne (Get-FileHash -LiteralPath $saves[1].FullName).Hash){throw 'B initial save differs.'}
$beforeB=@($roots|ForEach-Object{Geral-WorldSnapshot $_})
# Real original entry modes after B, intentionally inherited bitset pair.
$legacy=@(
    @{name='T';args=@();marker='GENERAL_LAUNCH_ENTRY_OK mode=T writes=0 log=0'},
    @{name='N';args=@('-MundoNovo');marker='GENERAL_LAUNCH_ENTRY_OK mode=N writes=0 log=0'},
    @{name='S';args=@('-NascentesPiloto');marker='GENERAL_LAUNCH_ENTRY_OK mode=S writes=0 log=0'},
    @{name='C';args=@('-CortadorQA');marker='GENERAL_STONECUTTER_LAUNCH_ENTRY_OK mode=T writes=0 log=0'},
    @{name='M';args=@('-MalhaAB');marker='GENERAL_LAUNCH_ENTRY_M_OK modes=2'}
)
foreach($case in $legacy){
    $env:TECHCRAFT_QA_MESH_BITSET='1';$env:TECHCRAFT_QA_MESH_BITSET_ROOT=$roots[1]
    $env:TECHCRAFT_JAVA_REF=if($case.name -ceq 'C'){$cjar}else{$jar}
    $modeArgs=$case.args
    $rows=@(& powershell.exe -NoProfile -ExecutionPolicy Bypass -File $launcher @modeArgs -ProvarProcesso)
    $status=$LASTEXITCODE;$rows|Write-Output
    if($status -ne 0 -or -not($rows -ccontains $case.marker) -or (($rows -join "`n") -cmatch 'MESH_BITSET_SCOPE_OK enabled=1')){throw "Legacy entry leaked bitset: $($case.name)"}
}
$afterB=@($roots|ForEach-Object{Geral-WorldSnapshot $_})
$env:TECHCRAFT_JAVA_REF=$jar
if(($beforeB -join "`n") -cne ($afterB -join "`n")){throw 'Legacy mode touched B saves.'}
Remove-Item Env:TECHCRAFT_QA_MESH_BITSET,Env:TECHCRAFT_QA_MESH_BITSET_ROOT -ErrorAction SilentlyContinue
Write-Output 'GERAL31_BITSET_REAL_ENTRY_OK B0=1 B1=1 T=1 N=1 S=1 C=1 M=2 roots_equal=1 legacy_bitset=0 B_saves_unchanged=1'
