# Prova real do executável headless, do MESMO main e Start-GeralGame
# usados pelo pacote. Não executa janela nem lê/escreve save do usuário.
param(
    [Parameter(Mandatory=$true)][string]$GameExe,
    [Parameter(Mandatory=$true)][string]$RedstonePrepRoot,
    [ValidateSet(1280,1296,1301,1317)][int]$ExpectedBaseLayers=1296,
    [ValidatePattern("^[0-9a-f]{64}$")][string]$ExpectedPrefixHash
)
$offLayerProof="REDSTONE_ROOT_SCOPE enabled=0 layers=$ExpectedBaseLayers item=0 block=0 recipe=0 save=refused"
$onLayerProof="REDSTONE_ROOT_SCOPE enabled=1 layers=$ExpectedBaseLayers item=1 block=1 recipe=1 save=v111"
# Same fixed atlas layout in both roots. Only reserved tile 836 may vary.
$script:atlasSuffix=$null
if(-not $ExpectedPrefixHash){
    if($ExpectedBaseLayers -ne 1296){throw "Forneça SHA256 independente do prefixo G25 deste perfil."}
    $ExpectedPrefixHash="fbda77e522c4d11d532b1e77d498228cb2032896fd5a467b38a192f4dc7f0bcc"
}
$reservedTile=$ExpectedBaseLayers-460
function Assert-AtlasScope([string]$line,[int]$enabled){
    $pattern='REDSTONE_ATLAS_SCOPE enabled='+$enabled+' layers='+$ExpectedBaseLayers+' reserved='+$reservedTile+' cobweb='+($reservedTile+1)+' transparent='+(1-$enabled)+' prefix='+$ExpectedPrefixHash+' suffix=([0-9a-f]{64})'
    if($line -cnotmatch $pattern){throw 'Atlas legado ou reserva redstone divergente'}
    $suffix=$Matches[1]
    if($null -eq $script:atlasSuffix){$script:atlasSuffix=$suffix}
    elseif($script:atlasSuffix -cne $suffix){throw 'Camadas após a reserva redstone divergiram entre processos'}
}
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
$packageProbe=Join-Path $package "qa-redstone-probe.dvxl"
Copy-Item -LiteralPath $fixtureSave -Destination $packageProbe
$controls[$packageProbe]=$fixtureHash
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
function Assert-RawSuccess($r,[string]$context) {
    if($r.code -ne 0){
        Write-Output $r.stdout
        Write-Output $r.stderr
        throw "$context process exited $($r.code) before proof"
    }
}
function Refuse([string]$cwd,[string]$reason) {
    $r=Raw $cwd
    Write-Output $r.stderr
    if($r.code -ne 1 -or $r.stderr -cnotmatch ("TECHCRAFT_LAUNCH_ROOT_REFUSED "+$reason)){throw "Processo não recusou $reason"}
}
foreach($mode in @('T','N','S','M-A','M-B')){
    Mode $mode
    $root=$roots[$mode]
    $stdout=Join-Path $outRoot "binding-$mode.txt";$stderr=Join-Path $outRoot "binding-$mode.err"
    $p=Start-GeralGame $package $exe $root $mode -CheckProcess -Stdout $stdout -Stderr $stderr
    $line=Get-Content -LiteralPath $stdout -Raw
    Write-Output $line
    if($p.ExitCode -ne 0){Write-Output (Get-Content -LiteralPath $stderr -Raw);throw "Binding $mode process exited $($p.ExitCode) before proof"}
    Assert-AtlasScope $line 0
    if($p.ExitCode -ne 0 -or $line -cnotmatch ("TECHCRAFT_LAUNCH_ROOT_OK mode="+$mode+" root=") -or $line -cnotmatch $offLayerProof -or $line -cnotmatch "REDSTONE_ROOT_DVXL enabled=0 same_fixture=1 version=111 refused"){throw "Binding $mode falhou"}
}
# Normal, sem flags: mantém exe-dir apesar de cwd fora do pacote.
Clear-Mode
$env:TECHCRAFT_UPDATE_URL=$null;$env:TECHCRAFT_JAVA_REF=$null
$r=Raw $outside;Write-Output $r.stdout
Assert-RawSuccess $r 'normal'
Assert-AtlasScope $r.stdout 0
if($r.code -ne 0 -or $r.stdout -cnotmatch 'TECHCRAFT_LAUNCH_ROOT_OK mode=normal root=' -or $r.stdout -notmatch ([regex]::Escape((Split-Path -Leaf $package)))){throw 'Modo comum não preservou exe-dir'}
# Even valid-looking env/marker cannot authorize the legacy process.
$scene=Join-Path $roots.T 'mundos/qa-bloco-redstone'
New-Item -ItemType Directory -Path $scene -Force|Out-Null
$marker=Join-Path $roots.T 'qa-redstone-block-root.txt'
$fixture='TECHCRAFT QA REDSTONE BLOCK ROOT 1'
Set-Content -LiteralPath $marker -Value $fixture -Encoding ascii -NoNewline
Copy-Item -LiteralPath (Join-Path $RedstonePrepRoot 'mundos/qa-bloco-redstone/meta.cfg') -Destination (Join-Path $scene 'meta.cfg')
Copy-Item -LiteralPath $fixtureSave -Destination (Join-Path $scene 'mundo.dvxl')
$controls[(Join-Path $scene 'mundo.dvxl')]=$fixtureHash
$env:TECHCRAFT_QA_REDSTONE_BLOCK='1'
$env:TECHCRAFT_QA_REDSTONE_BLOCK_ROOT=$roots.T
$r=Raw $roots.T
Assert-RawSuccess $r 'inherited normal'
Assert-AtlasScope $r.stdout 0
if($r.code -ne 0 -or $r.stdout -cnotmatch 'mode=normal root=' -or $r.stdout -cnotmatch $offLayerProof -or $r.stdout -cnotmatch 'REDSTONE_ROOT_DVXL enabled=0 same_fixture=1 version=111 refused'){throw 'Legado aceitou autorização herdada'}
Mode T;Set-GeralLaunchRoot $package $exe $roots.T 'T'
$env:TECHCRAFT_QA_REDSTONE_BLOCK='1';$env:TECHCRAFT_QA_REDSTONE_BLOCK_ROOT=$roots.T
$r=Raw $roots.T;Write-Output $r.stdout
Assert-RawSuccess $r 'authenticated T-on'
Assert-AtlasScope $r.stdout 1
if($r.code -ne 0 -or $r.stdout -cnotmatch $onLayerProof -or $r.stdout -cnotmatch 'REDSTONE_ROOT_DVXL enabled=1 same_fixture=1 version=111 opened'){throw 'T não ativou V111'}
$env:TECHCRAFT_QA_REDSTONE_BLOCK_ROOT=$null;Refuse $roots.T 'Flags'
$env:TECHCRAFT_QA_REDSTONE_BLOCK_ROOT=$roots.T;$env:TECHCRAFT_QA_REDSTONE_BLOCK=$null;Refuse $roots.T 'Flags'
$env:TECHCRAFT_QA_REDSTONE_BLOCK='0';Refuse $roots.T 'Flags'
$env:TECHCRAFT_QA_REDSTONE_BLOCK='1';$env:TECHCRAFT_QA_REDSTONE_BLOCK_ROOT=$roots.N;Refuse $roots.T 'Flags'
$env:TECHCRAFT_QA_REDSTONE_BLOCK_ROOT=$roots.T
Set-Content -LiteralPath $marker -Value 'alterado' -Encoding ascii -NoNewline;Refuse $roots.T 'Flags'
Set-Content -LiteralPath $marker -Value $fixture -Encoding ascii -NoNewline
Remove-Item -LiteralPath (Join-Path $scene 'meta.cfg');Refuse $roots.T 'Flags'
Copy-Item -LiteralPath (Join-Path $RedstonePrepRoot 'mundos/qa-bloco-redstone/meta.cfg') -Destination (Join-Path $scene 'meta.cfg')
foreach($mode in @('N','S','M-A','M-B')){
    Mode $mode;Set-GeralLaunchRoot $package $exe $roots[$mode] $mode
    $env:TECHCRAFT_QA_REDSTONE_BLOCK='1';$env:TECHCRAFT_QA_REDSTONE_BLOCK_ROOT=$roots[$mode]
    Refuse $roots[$mode] 'Flags'
}
if((Get-FileHash -LiteralPath $fixtureSave).Hash -cne $fixtureHash){throw 'Fonte V111 alterada'}
Write-Output 'REDSTONE_AUTH_DVXL_OK on=1 off=6 source_unchanged=1'
Write-Output 'REDSTONE_AUTH_PROCESS_OK on=1 off=6 inherited_normal_off=1 invalid_pair=4 invalid_fixture=2 non_t_refused=4'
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
foreach($save in $controls.Keys){
    if((Get-FileHash -LiteralPath $save).Hash -cne $controls[$save]){throw 'Probe alterou controle DVXL'}
}
if(@(Get-ChildItem -LiteralPath $package -Recurse -Filter 'jogo.log' -File).Count -ne 0){throw 'Probe criou log'}
Write-Output 'GENERAL_LAUNCH_PROCESS_OK modes=5 normal=1 refused=14 link=1 helper_hash=1 saves_unchanged=1 no_log=1'
Clear-Mode
