# Prova real do executável headless, do MESMO main e Start-GeralGame
# usados pelo pacote. Não executa janela nem lê/escreve save do usuário.
param([Parameter(Mandatory=$true)][string]$GameExe,[Parameter(Mandatory=$true)][string]$RedstonePrepRoot,[Parameter(Mandatory=$true)][string]$SlabPrepRoot)
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot 'Liga-Raiz-Geral.ps1')
$base=Join-Path ([IO.Path]::GetTempPath()) ('tc-launch-root-'+[guid]::NewGuid().ToString('N'))
$package=Join-Path $base 'package'
$outRoot=Join-Path $base 'saidas'
$outside=Join-Path $base 'fora'
New-Item -ItemType Directory -Path @($package,$outRoot,$outside) -Force|Out-Null
$exe=Join-Path $package $(if($IsWindows -or $env:OS -eq 'Windows_NT'){'TechCraft-Visual-B.exe'}else{'TechCraft-Visual-B'})
Copy-Item -LiteralPath $GameExe -Destination $exe
if(-not ($IsWindows -or $env:OS -eq 'Windows_NT')){chmod +x $exe}
$exeSha=(Get-FileHash -LiteralPath $exe).Hash
$source='b4837e39e80e8b5fa798c248580432cc5fa9da7b'
$jar=Join-Path $outside 'fixture.jar'
Set-Content -LiteralPath $jar -Value 'fixture só de caminho/hash' -Encoding ascii -NoNewline
$jarSha=(Get-FileHash -LiteralPath $jar).Hash
$helper=Join-Path $package 'Preparar-Navio.exe'
Set-Content -LiteralPath $helper -Value 'fixture helper não executado' -Encoding ascii -NoNewline
$helperSha=(Get-FileHash -LiteralPath $helper).Hash
$manifestPath=Join-Path $package 'previa-manifesto.json'
$manifest=@{tipo='previa-geral-25';fonte=$source;sha256=$exeSha;navio_preparador_sha256=$helperSha}
$manifest|ConvertTo-Json|Set-Content -LiteralPath $manifestPath -Encoding utf8
$manifestOriginal=Get-Content -LiteralPath $manifestPath -Raw
$m=Geral-Manifest $package $exe
Assert-GeralHelper $package $helper 'navio_preparador_sha256' $m
Set-Content -LiteralPath $helper -Value 'alterado' -Encoding ascii -NoNewline
$helperRefused=$false
try{Assert-GeralHelper $package $helper 'navio_preparador_sha256' $m}catch{$helperRefused=$true}
if(-not $helperRefused){throw 'Auxiliar alterado aceito.'}
Set-Content -LiteralPath $helper -Value 'fixture helper não executado' -Encoding ascii -NoNewline
$pair=Join-Path $package ('malha-ab-'+[guid]::NewGuid().ToString('N'))
$roots=@{
    T=(Join-Path $package 'qa-end-nativo')
    N=(Join-Path $package 'mundo-livre')
    S=(Join-Path $package 'mundo-nascentes-piloto')
    'M-A'=(Join-Path $pair 'A')
    'M-B'=(Join-Path $pair 'B')
}
$controls=@{}
$fixtureSave=Join-Path $RedstonePrepRoot "mundos/qa-bloco-redstone/mundo.dvxl"
$fixtureHash=(Get-FileHash -LiteralPath $fixtureSave).Hash
$slabSave=Join-Path $SlabPrepRoot "mundos/qa-lajes-pedra/mundo.dvxl"
$mixedSave=Join-Path $SlabPrepRoot "qa-lajes-redstone-probe.dvxl"
$slabHash=(Get-FileHash -LiteralPath $slabSave).Hash
$mixedHash=(Get-FileHash -LiteralPath $mixedSave).Hash
$packageProbe=Join-Path $package "qa-redstone-probe.dvxl"
Copy-Item -LiteralPath $fixtureSave -Destination $packageProbe
$controls[$packageProbe]=$fixtureHash
foreach($row in @(@($slabSave,"qa-lajes-probe.dvxl",$slabHash),@($mixedSave,"qa-lajes-redstone-probe.dvxl",$mixedHash))){
    $to=Join-Path $package $row[1];Copy-Item -LiteralPath $row[0] -Destination $to;$controls[$to]=$row[2]
}
foreach($mode in @('T','N','S','M-A','M-B')){
    $root=$roots[$mode];$world=Join-Path $root 'mundos/controle'
    New-Item -ItemType Directory -Path $world -Force|Out-Null
    Set-Content -LiteralPath (Join-Path $root 'atualizador.txt') -Value 'off' -Encoding ascii -NoNewline
    $save=Join-Path $world 'mundo.dvxl'
    Set-Content -LiteralPath $save -Value $(if($mode.StartsWith('M-')){'controle M igual'}else{"controle $mode"}) -Encoding ascii -NoNewline
    $controls[$save]=(Get-FileHash -LiteralPath $save).Hash
    $probe=Join-Path $root "qa-redstone-probe.dvxl"
    Copy-Item -LiteralPath $fixtureSave -Destination $probe
    $controls[$probe]=$fixtureHash
    foreach($row in @(@($slabSave,"qa-lajes-probe.dvxl",$slabHash),@($mixedSave,"qa-lajes-redstone-probe.dvxl",$mixedHash))){
        $to=Join-Path $root $row[1];Copy-Item -LiteralPath $row[0] -Destination $to;$controls[$to]=$row[2]
    }
}
$initial=(Get-FileHash -LiteralPath (Join-Path $roots['M-A'] 'mundos/controle/mundo.dvxl')).Hash
@("save_inicial_sha256=$initial","exe_sha256=$exeSha","java_sha256=$jarSha","ordem=AB")|Set-Content -LiteralPath (Join-Path $pair 'identidade.txt') -Encoding ascii
function Clear-Mode {
    Clear-GeralLaunchRoot
    Get-ChildItem Env:|Where-Object {$_.Name -like 'TECHCRAFT_QA_*'}|ForEach-Object {Remove-Item -LiteralPath ("Env:"+$_.Name)}
    foreach($key in @('TECHCRAFT_END_NAVIO_NOVOS_MUNDOS','TECHCRAFT_END_NAVIO_EXIGIR','TECHCRAFT_NASCENTES_NOVO_MUNDO','TECHCRAFT_MALHA_PARCIAL','TECHCRAFT_ENTITY_FACE_ARRAY','TECHCRAFT_PERF_HUD_EXATO','TECHCRAFT_PERF_VISIBLE_QUEUE','TECHCRAFT_PERF_FRUSTUM_MASK')){
        Remove-Item -LiteralPath ("Env:"+$key) -ErrorAction SilentlyContinue
    }
    $env:TECHCRAFT_UPDATE_URL='off'
    $env:TECHCRAFT_JAVA_REF=$jar
}
function Mode([string]$mode) {
    Clear-Mode
    $root=$roots[$mode]
    switch -CaseSensitive ($mode){
        T {
            $env:TECHCRAFT_QA_END_NATIVO_ROOT=$root
            $env:TECHCRAFT_QA_PHANTOM_ROOT=$root
            $env:TECHCRAFT_QA_PHANTOM_TIMING='1'
            $env:TECHCRAFT_QA_PHANTOM_NATURAL='1'
            $env:TECHCRAFT_QA_ICONES='1'
        }
        N {$env:TECHCRAFT_END_NAVIO_NOVOS_MUNDOS='1';$env:TECHCRAFT_END_NAVIO_EXIGIR='1'}
        S {$env:TECHCRAFT_NASCENTES_NOVO_MUNDO='1'}
        {$_ -cin @('M-A','M-B')} {
            $env:TECHCRAFT_QA_MALHA_AB_ROOT=$root
            $env:TECHCRAFT_QA_MALHA_AB_MODE=if($mode -ceq 'M-A'){'A'}else{'B'}
            if($mode -ceq 'M-B'){
                $env:TECHCRAFT_MALHA_PARCIAL='1'
                $env:TECHCRAFT_ENTITY_FACE_ARRAY='1'
                $env:TECHCRAFT_PERF_HUD_EXATO='1'
                $env:TECHCRAFT_PERF_VISIBLE_QUEUE='1'
                $env:TECHCRAFT_PERF_FRUSTUM_MASK='1'
            }
        }
    }
}
$script:count=0
function Raw([string]$cwd) {
    $script:count++
    $stdout=Join-Path $outRoot "out-$($script:count).txt"
    $stderr=Join-Path $outRoot "err-$($script:count).txt"
    $p=Start-Process -FilePath $exe -WorkingDirectory $cwd -ArgumentList '--techcraft-launch-root-check' -RedirectStandardOutput $stdout -RedirectStandardError $stderr -Wait -PassThru
    return @{code=$p.ExitCode;stdout=(Get-Content -LiteralPath $stdout -Raw);stderr=(Get-Content -LiteralPath $stderr -Raw)}
}
function Refuse([string]$cwd,[string]$reason) {
    $r=Raw $cwd
    Write-Output $r.stderr
    if($r.code -ne 1 -or $r.stderr -cnotmatch ("TECHCRAFT_LAUNCH_ROOT_REFUSED "+$reason)){throw "Processo não recusou $reason"}
}

function Assert-Capabilities($r,[int]$slab,[int]$rsb){
    $len=if($slab){993}elseif($rsb){947}else{941}
    $recipe=if($slab){'split'}else{'legacy'}
    $layers=if($rsb){837}else{836}
    $rsbSave=if($rsb){'v111'}else{'refused'}
    $rsbProbe=if($rsb){'opened'}else{'refused'}
    $mixed=[int]($slab -and $rsb)
    Write-Output $r.stdout
    if($r.code -ne 0 -or $r.stdout -cnotmatch "REGULAR_SLAB_ROOT_SCOPE enabled=$slab redstone=$rsb registry=$len item=$slab lava_holes=7 recipe=$recipe" -or
       $r.stdout -cnotmatch "REGULAR_SLAB_ROOT_DVXL mixed=0 enabled=$slab redstone=$rsb accepted=$slab same_fixture=1 unchanged=1" -or
       $r.stdout -cnotmatch "REGULAR_SLAB_ROOT_DVXL mixed=1 enabled=$slab redstone=$rsb accepted=$mixed same_fixture=1 unchanged=1" -or
       $r.stdout -cnotmatch "REDSTONE_ROOT_SCOPE enabled=$rsb layers=$layers item=$rsb block=$rsb recipe=$rsb save=$rsbSave" -or
       $r.stdout -cnotmatch "REDSTONE_ROOT_DVXL enabled=$rsb same_fixture=1 version=111 $rsbProbe"){throw "Capabilities $slab/$rsb refused or leaked: $($r.stderr)"}
}
try{
    # All five legitimate modes first, both capabilities absent.
    foreach($mode in @('T','N','S','M-A','M-B')){
        Mode $mode;Set-GeralLaunchRoot $package $exe $roots[$mode] $mode
        $r=Raw $roots[$mode];Assert-Capabilities $r 0 0
    }
    # The original V111 scene and new V115 dry scene both match the
    # prepared bytes. No user save or artifact outside temp is modified.
    $scene=Join-Path $roots.T 'mundos/qa-bloco-redstone'
    $slabScene=Join-Path $roots.T 'mundos/qa-lajes-pedra'
    New-Item -ItemType Directory -Path @($scene,$slabScene)|Out-Null
    foreach($row in @(@($RedstonePrepRoot,'qa-bloco-redstone',$scene,$fixtureHash),@($SlabPrepRoot,'qa-lajes-pedra',$slabScene,$slabHash))){
        foreach($file in @('meta.cfg','mundo.dvxl')){
            $src=Join-Path $row[0] ("mundos/"+$row[1]+"/"+$file);$dst=Join-Path $row[2] $file
            Copy-Item -LiteralPath $src -Destination $dst;$controls[$dst]=(Get-FileHash -LiteralPath $src).Hash
        }
    }
    $slabMarker=Join-Path $roots.T 'qa-regular-slab-root.txt'
    $rsbMarker=Join-Path $roots.T 'qa-redstone-block-root.txt'
    Copy-Item -LiteralPath (Join-Path $SlabPrepRoot 'qa-regular-slab-root.txt') -Destination $slabMarker
    Copy-Item -LiteralPath (Join-Path $RedstonePrepRoot 'qa-redstone-block-root.txt') -Destination $rsbMarker
    # Legacy process ignores even credible inherited pairs and marker.
    Clear-Mode;$env:TECHCRAFT_UPDATE_URL=$null;$env:TECHCRAFT_JAVA_REF=$null
    $env:TECHCRAFT_QA_REGULAR_SLAB='1';$env:TECHCRAFT_QA_REGULAR_SLAB_ROOT=$roots.T
    $env:TECHCRAFT_QA_REDSTONE_BLOCK='1';$env:TECHCRAFT_QA_REDSTONE_BLOCK_ROOT=$roots.T
    $r=Raw $roots.T;Assert-Capabilities $r 0 0
    function Pairs([int]$slab,[int]$rsb){
        Mode T;Set-GeralLaunchRoot $package $exe $roots.T 'T'
        if($slab){$env:TECHCRAFT_QA_REGULAR_SLAB='1';$env:TECHCRAFT_QA_REGULAR_SLAB_ROOT=$roots.T}
        if($rsb){$env:TECHCRAFT_QA_REDSTONE_BLOCK='1';$env:TECHCRAFT_QA_REDSTONE_BLOCK_ROOT=$roots.T}
    }
    foreach($pair in @(@(1,0),@(0,1),@(1,1))){
        Pairs $pair[0] $pair[1];Assert-Capabilities (Raw $roots.T) $pair[0] $pair[1]
    }
    # Half pairs, wrong value, wrong root, bad marker and missing scene.
    Pairs 1 1;$env:TECHCRAFT_QA_REGULAR_SLAB_ROOT=$null;Refuse $roots.T 'Flags'
    Pairs 1 1;$env:TECHCRAFT_QA_REGULAR_SLAB=$null;Refuse $roots.T 'Flags'
    Pairs 1 1;$env:TECHCRAFT_QA_REGULAR_SLAB='0';Refuse $roots.T 'Flags'
    Pairs 1 1;$env:TECHCRAFT_QA_REGULAR_SLAB_ROOT=$roots.N;Refuse $roots.T 'Flags'
    Pairs 1 1;Set-Content -LiteralPath $slabMarker -Value 'alterado' -Encoding ascii -NoNewline;Refuse $roots.T 'Flags'
    Copy-Item -LiteralPath (Join-Path $SlabPrepRoot 'qa-regular-slab-root.txt') -Destination $slabMarker -Force
    Remove-Item -LiteralPath (Join-Path $slabScene 'meta.cfg');Refuse $roots.T 'Flags'
    Copy-Item -LiteralPath (Join-Path $SlabPrepRoot 'mundos/qa-lajes-pedra/meta.cfg') -Destination (Join-Path $slabScene 'meta.cfg')
    foreach($mode in @('N','S','M-A','M-B')){
        Mode $mode;Set-GeralLaunchRoot $package $exe $roots[$mode] $mode
        $env:TECHCRAFT_QA_REGULAR_SLAB='1';$env:TECHCRAFT_QA_REGULAR_SLAB_ROOT=$roots[$mode]
        Refuse $roots[$mode] 'Flags'
    }
    foreach($f in $controls.Keys){if((Get-FileHash -LiteralPath $f).Hash -cne $controls[$f]){throw "Changed control $f"}}
    if((Get-FileHash -LiteralPath $slabSave).Hash -cne $slabHash -or (Get-FileHash -LiteralPath $mixedSave).Hash -cne $mixedHash -or (Get-FileHash -LiteralPath $fixtureSave).Hash -cne $fixtureHash){throw 'Changed source'}
    Write-Output 'REGULAR_SLAB_AUTH_PROCESS_OK none=6 slab_only=1 redstone_only=1 both=1 invalid_pair=4 invalid_fixture=2 non_t_refused=4 v115=1 v111=1 mixed=1 lava_holes=7 hashes_exact=1'
}finally{
    Clear-Mode
    Remove-Item -LiteralPath $base -Recurse -Force
}
