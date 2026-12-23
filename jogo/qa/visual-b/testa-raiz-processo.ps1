# Prova real do executável headless, do MESMO main e Start-GeralGame
# usados pelo pacote. Não executa janela nem lê/escreve save do usuário.
param([Parameter(Mandatory=$true)][string]$GameExe,[string]$EyeStage)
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
$source='0c06f9374d926f0bdabd97282db5af09d83fc676'
$jar=Join-Path $outside 'fixture.jar'
Set-Content -LiteralPath $jar -Value 'fixture só de caminho/hash' -Encoding ascii -NoNewline
$jarSha=(Get-FileHash -LiteralPath $jar).Hash
$helper=Join-Path $package 'Preparar-Navio.exe'
Set-Content -LiteralPath $helper -Value 'fixture helper não executado' -Encoding ascii -NoNewline
$helperSha=(Get-FileHash -LiteralPath $helper).Hash
$manifestPath=Join-Path $package 'previa-manifesto.json'
$manifest=@{tipo='previa-geral-23';fonte=$source;sha256=$exeSha;navio_preparador_sha256=$helperSha}
if($EyeStage){$manifest.eye_qa=$true}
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
foreach($mode in @('T','N','S','M-A','M-B')){
    $root=$roots[$mode];$world=Join-Path $root 'mundos/controle'
    New-Item -ItemType Directory -Path $world -Force|Out-Null
    Set-Content -LiteralPath (Join-Path $root 'atualizador.txt') -Value 'off' -Encoding ascii -NoNewline
    $save=Join-Path $world 'mundo.dvxl'
    Set-Content -LiteralPath $save -Value $(if($mode.StartsWith('M-')){'controle M igual'}else{"controle $mode"}) -Encoding ascii -NoNewline
    $controls[$save]=(Get-FileHash -LiteralPath $save).Hash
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
if($EyeStage){
    . (Join-Path $PSScriptRoot 'prepare-eye-ender-scene.ps1')
    $eyeSource=@{}
    foreach($rel in @('qa-eye-ender-root.txt','mundos/qa-olhos-do-ender/qa-eye-ender-world.txt','mundos/qa-olhos-do-ender/meta.cfg','mundos/qa-olhos-do-ender/mundo.dvxl')){
        $eyeSource[$rel]=(Get-FileHash -LiteralPath (Join-Path $EyeStage $rel)).Hash
    }
    $null=Add-EyeEnderScene $roots.T $EyeStage
    # Same signed scene in ordinary executable root must remain off.
    New-Item -ItemType Directory -Path (Join-Path $package 'mundos') -Force|Out-Null
    $null=Add-EyeEnderScene $package $EyeStage
}
foreach($mode in @('T','N','S','M-A','M-B')){
    Mode $mode
    $root=$roots[$mode]
    $stdout=Join-Path $outRoot "binding-$mode.txt";$stderr=Join-Path $outRoot "binding-$mode.err"
    $p=Start-GeralGame $package $exe $root $mode -CheckProcess -Stdout $stdout -Stderr $stderr
    $line=Get-Content -LiteralPath $stdout -Raw
    Write-Output $line
    if($p.ExitCode -ne 0 -or $line -cnotmatch ("TECHCRAFT_LAUNCH_ROOT_OK mode="+$mode+" root=")){throw "Binding $mode falhou"}
    if($EyeStage){
        $expectedEye=if($mode -ceq 'T'){1}else{0}
        if($line -cnotmatch ("EYE_ROOT_SCOPE enabled="+$expectedEye+" mode="+$mode)){throw "Escopo Eye incorreto: $mode"}
    }
}
# Normal, sem flags: mantém exe-dir apesar de cwd fora do pacote.
Clear-Mode
$env:TECHCRAFT_UPDATE_URL=$null;$env:TECHCRAFT_JAVA_REF=$null
$r=Raw $outside;Write-Output $r.stdout
if($EyeStage){
    if($r.stdout -cnotmatch 'EYE_ROOT_SCOPE enabled=0 mode=normal'){throw 'Eye comum escapou da autorização'}
    foreach($rpath in $eyeSource.Keys){
        if((Get-FileHash -LiteralPath (Join-Path $EyeStage $rpath)).Hash -cne $eyeSource[$rpath] -or
           (Get-FileHash -LiteralPath (Join-Path $roots.T $rpath)).Hash -cne $eyeSource[$rpath] -or
           (Get-FileHash -LiteralPath (Join-Path $package $rpath)).Hash -cne $eyeSource[$rpath]){throw 'Fonte ou copia Eye modificada'}
    }
    # Authenticated T with the identical scene but manifest flag absent.
    $manifest.Remove('eye_qa');$manifest|ConvertTo-Json|Set-Content -LiteralPath $manifestPath -Encoding utf8
    Mode T;Set-GeralLaunchRoot $package $exe $roots.T 'T'
    $negative=Raw $roots.T
    if($negative.code -ne 0 -or $negative.stdout -cnotmatch 'EYE_ROOT_SCOPE enabled=0 mode=T'){throw 'Eye aceitou manifesto sem flag'}
    Set-Content -LiteralPath $manifestPath -Value $manifestOriginal -Encoding utf8 -NoNewline
    $manifest.eye_qa=$true
    # Same bound process, missing per-world marker fails closed.
    $roomMarker=Join-Path $roots.T 'mundos/qa-olhos-do-ender/qa-eye-ender-world.txt'
    Remove-Item -LiteralPath $roomMarker
    Mode T;Set-GeralLaunchRoot $package $exe $roots.T 'T'
    $negative=Raw $roots.T
    if($negative.code -ne 0 -or $negative.stdout -cnotmatch 'EYE_ROOT_SCOPE enabled=0 mode=T'){throw 'Eye aceitou cena sem marker'}
    Copy-Item -LiteralPath (Join-Path $EyeStage 'mundos/qa-olhos-do-ender/qa-eye-ender-world.txt') -Destination $roomMarker
    if((Get-FileHash -LiteralPath $roomMarker).Hash -cne $eyeSource['mundos/qa-olhos-do-ender/qa-eye-ender-world.txt']){throw 'Marker Eye mudou'}
    Write-Output 'EYE_AUTH_PROCESS_OK T_on=1 normal_off=1 non_t_off=4 manifest_off=1 marker_off=1 source_unchanged=1'
    Clear-Mode
}
if($r.code -ne 0 -or $r.stdout -cnotmatch 'TECHCRAFT_LAUNCH_ROOT_OK mode=normal root=' -or $r.stdout -notmatch ([regex]::Escape((Split-Path -Leaf $package)))){throw 'Modo comum não preservou exe-dir'}
# Provas negativas do processo, sem depender de preflight PowerShell.
Mode T;Set-GeralLaunchRoot $package $exe $roots.T 'T'
Refuse $roots.N 'Cwd'
$env:TECHCRAFT_GERAL_LAUNCH_ROOT=$roots.N
Refuse $roots.N 'Root'
Set-GeralLaunchRoot $package $exe $roots.T 'T'
$env:TECHCRAFT_GERAL_LAUNCH_MODE='invalid'
Refuse $roots.T 'Flags'
Set-GeralLaunchRoot $package $exe $roots.T 'T'
$env:TECHCRAFT_GERAL_LAUNCH_ROOT=$null
Refuse $roots.T 'Root'
Clear-GeralLaunchRoot # flags QA legadas permanecem: não há autorização
Refuse $roots.T 'Flags'
Mode N;Set-GeralLaunchRoot $package $exe $roots.N 'N'
$env:TECHCRAFT_NASCENTES_NOVO_MUNDO='1'
Refuse $roots.N 'Flags'
Mode N;Set-GeralLaunchRoot $package $exe $roots.N 'N'
$env:TECHCRAFT_UPDATE_URL='on'
Refuse $roots.N 'Flags'
Mode N;Set-GeralLaunchRoot $package $exe $roots.N 'N'
$updater=Join-Path $roots.N 'atualizador.txt'
Set-Content -LiteralPath $updater -Value 'on' -Encoding ascii -NoNewline
Refuse $roots.N 'Updater'
Set-Content -LiteralPath $updater -Value 'off' -Encoding ascii -NoNewline
$marker=Join-Path $roots.N 'techcraft-geral-root.txt'
$markerOriginal=Get-Content -LiteralPath $marker -Raw
Set-Content -LiteralPath $marker -Value 'marker alterado' -Encoding ascii -NoNewline
Refuse $roots.N 'Marker'
Set-Content -LiteralPath $marker -Value $markerOriginal -Encoding ascii -NoNewline
$manifest.sha256='0'*64
$manifest|ConvertTo-Json|Set-Content -LiteralPath $manifestPath -Encoding utf8
Refuse $roots.N 'Manifest'
Set-Content -LiteralPath $manifestPath -Value $manifestOriginal -Encoding utf8 -NoNewline
Mode T;Set-GeralLaunchRoot $package $exe $roots.T 'T'
$env:TECHCRAFT_QA_CAT_ROOT=$roots.N
Refuse $roots.T 'Flags'
Mode M-B;Set-GeralLaunchRoot $package $exe $roots['M-B'] 'M-B'
$env:TECHCRAFT_PERF_FRUSTUM_MASK=$null
Refuse $roots['M-B'] 'Flags'
Mode M-A;Set-GeralLaunchRoot $package $exe $roots['M-A'] 'M-A'
$save=Join-Path $roots['M-A'] 'mundos/controle/mundo.dvxl'
Set-Content -LiteralPath $save -Value 'controle corrupto' -Encoding ascii -NoNewline
Refuse $roots['M-A'] 'MeshIdentity'
Set-Content -LiteralPath $save -Value 'controle M igual' -Encoding ascii -NoNewline
# Link dentro de root: reparse point no Windows, symlink no Linux.
Mode S;Set-GeralLaunchRoot $package $exe $roots.S 'S'
$link=Join-Path $roots.S 'mundos/atalho'
$sentinel=Join-Path $outside 'controle-intacto.txt'
Set-Content -LiteralPath $sentinel -Value 'preservado' -Encoding ascii -NoNewline
if($IsWindows -or $env:OS -eq 'Windows_NT'){
    New-Item -ItemType Junction -Path $link -Target $outside|Out-Null
}else{
    New-Item -ItemType SymbolicLink -Path $link -Target $outside|Out-Null
}
Refuse $roots.S 'Link'
if($IsWindows -or $env:OS -eq 'Windows_NT'){cmd /c rmdir "$link"|Out-Null}else{Remove-Item -LiteralPath $link}
if((Get-Content -LiteralPath $sentinel -Raw) -cne 'preservado'){throw 'Link alterou controle externo'}
# Independent optional pair: reject partial or non-T usage, and
# ignore inherited flags in ordinary main (no packaged root).
if($env:TC_EXPECT_LIGHT_SCOPE -ceq '1'){
    Mode T;Set-GeralLaunchRoot $package $exe $roots.T 'T'
    $env:TECHCRAFT_QA_LIGHT_CLOSURE='1';$env:TECHCRAFT_QA_DIRECT_SKY='1'
    $r=Raw $roots.T;Write-Output $r.stdout
    if($r.code -ne 0 -or $r.stdout -cnotmatch 'LIGHT_QA_PROCESS_OK closure=1 direct_sky=1'){throw 'Par luz T não ativado.'}
    $env:TECHCRAFT_QA_DIRECT_SKY=$null
    Refuse $roots.T 'Flags'
    Mode T;Set-GeralLaunchRoot $package $exe $roots.T 'T'
    $r=Raw $roots.T
    if($r.code -ne 0 -or $r.stdout -cnotmatch 'LIGHT_QA_PROCESS_OK closure=0 direct_sky=0'){throw 'T legado mudou.'}
    foreach($mode in @('N','S','M-A','M-B')){
        Mode $mode;Set-GeralLaunchRoot $package $exe $roots[$mode] $mode
        $env:TECHCRAFT_QA_LIGHT_CLOSURE='1';$env:TECHCRAFT_QA_DIRECT_SKY='1'
        Refuse $roots[$mode] 'Flags'
    }
    Clear-Mode
    $env:TECHCRAFT_QA_LIGHT_CLOSURE='1';$env:TECHCRAFT_QA_DIRECT_SKY='1'
    $env:TECHCRAFT_UPDATE_URL=$null;$env:TECHCRAFT_JAVA_REF=$null
    $r=Raw $outside;Write-Output $r.stdout
    if($r.code -ne 0 -or $r.stdout -cnotmatch 'LIGHT_QA_PROCESS_OK closure=0 direct_sky=0'){throw 'Luz de QA vazou ao jogo comum.'}
    Clear-Mode
    Write-Output 'GENERAL_LIGHT_SCOPE_OK T_on=1 T_off=1 ordinary_off=1 partial_refused=1 non_t_refused=4'
}
foreach($save in $controls.Keys){
    if((Get-FileHash -LiteralPath $save).Hash -cne $controls[$save]){throw 'Probe alterou controle DVXL'}
}
if(@(Get-ChildItem -LiteralPath $package -Recurse -Filter 'jogo.log' -File).Count -ne 0){throw 'Probe criou log'}
Write-Output 'GENERAL_LAUNCH_PROCESS_OK modes=5 normal=1 refused=14 link=1 helper_hash=1 saves_unchanged=1 no_log=1'
Clear-Mode
