# Auxiliar da futura prévia geral, não distribui nem duplica o jogo.
# O lançador geral resolve o Java local e passa os dois executáveis verificados.
param(
    [Parameter(Mandatory=$true)][string]$GameExe,
    [Parameter(Mandatory=$true)][string]$SceneExe,
    [Parameter(Mandatory=$true)][string]$JavaJar,
    [switch]$PrepararSemAbrir,
    [switch]$PrimeiroB,
    [switch]$ProvarProcesso
)
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot 'Liga-Raiz-Geral.ps1')
Clear-GeralLaunchRoot
function RealFile([string]$Path) {
    $f=Get-Item -LiteralPath $Path -Force
    if($f.PSIsContainer -or ($f.Attributes -band [IO.FileAttributes]::ReparsePoint)){throw 'Arquivo fora da bancada.'}
    return $f.FullName
}
function RealDir([string]$Path) {
    $f=Get-Item -LiteralPath $Path -Force
    if(-not $f.PSIsContainer -or ($f.Attributes -band [IO.FileAttributes]::ReparsePoint)){throw 'Diretorio fora da bancada.'}
    return $f.FullName
}
try {
    $package=RealDir $PSScriptRoot
    if($ProvarProcesso){Assert-GeralProcessProof $package; if($PrepararSemAbrir){throw "Prova exige caminho real."}}
    $exe=RealFile $GameExe
    $scene=RealFile $SceneExe
    $jar=RealFile $JavaJar
    # A ferramenta e o jogo pertencem ao pacote; o JAR pode estar em outro
    # disco, mas só é lido em runtime por referência local.
    foreach($file in @($exe,$scene)) {
        if((Split-Path -Parent $file) -ine $package){throw 'Use os executaveis do mesmo pacote geral.'}
    }
    if([IO.Path]::GetExtension($jar) -ine '.jar'){throw 'Referencia Java invalida.'}
    if(-not $PrepararSemAbrir){
        $manifest=Geral-Manifest $package $exe
        Assert-GeralHelper $package (Join-Path $package "Jogar-Malha-AB.ps1") 'malha_helper_sha256' $manifest
        Assert-GeralHelper $package $scene 'malha_preparador_sha256' $manifest
    }
    $pair=Join-Path $package ('malha-ab-'+[Guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $pair | Out-Null
    $a=Join-Path $pair 'A'
    $b=Join-Path $pair 'B'
    Get-ChildItem Env: | Where-Object {$_.Name -like 'TECHCRAFT_QA_*'} |
        ForEach-Object {Remove-Item -LiteralPath ('Env:'+$_.Name)}
    if (@(Get-ChildItem Env: | Where-Object {$_.Name -like 'TECHCRAFT_QA_*'}).Count -ne 0) { throw 'QA herdado na preparação M.' }
    Write-Output 'MESH_AB_SCOPE_CLEAN_OK qa=0 shulker=0'
    Remove-Item -LiteralPath Env:TECHCRAFT_PERF_SNAPSHOT_HALO -ErrorAction SilentlyContinue
    if(Test-Path -LiteralPath Env:TECHCRAFT_PERF_SNAPSHOT_HALO){throw 'Halo herdado no preparador.'}
    Write-Output 'MESH_AB_HALO_PREP_CLEAN_OK'
    & $scene $a
    if($LASTEXITCODE -ne 0){throw 'Preparador da bancada falhou.'}
    if(Test-Path -LiteralPath $b){throw 'Raiz B precisa ser nova.'}
    foreach($item in (Get-ChildItem -LiteralPath $a -Recurse -Force)) {
        if($item.Attributes -band [IO.FileAttributes]::ReparsePoint){throw 'Bancada nao aceita atalhos.'}
    }
    Copy-Item -LiteralPath $a -Destination $b -Recurse
    $filesA=@(Get-ChildItem -LiteralPath $a -Recurse -Force -File)
    $filesB=@(Get-ChildItem -LiteralPath $b -Recurse -Force -File)
    if($filesA.Count -ne $filesB.Count -or $filesA.Count -eq 0){throw 'Copia incompleta.'}
    foreach($file in $filesA) {
        $relative=$file.FullName.Substring($a.Length+1)
        $copy=Join-Path $b $relative
        if((Get-FileHash -LiteralPath $file.FullName).Hash -cne (Get-FileHash -LiteralPath $copy).Hash){throw 'Copia A/B nao e identica.'}
    }
    $save=@($filesA | Where-Object Name -eq 'mundo.dvxl')
    if($save.Count -ne 1){throw 'Bancada exige um unico save.'}
    $exeSha=(Get-FileHash -LiteralPath $exe).Hash
    $javaSha=(Get-FileHash -LiteralPath $jar).Hash
    @(("save_inicial_sha256="+(Get-FileHash -LiteralPath $save[0].FullName).Hash),
      ("exe_sha256="+$exeSha),
      ("java_sha256="+$javaSha),
      ("ordem="+$(if($PrimeiroB){'BA'}else{'AB'}))) | Set-Content -LiteralPath (Join-Path $pair 'identidade.txt') -Encoding ascii
    Write-Output 'MESH_AB_COPY_OK identical=1 fresh=2 updater=off'
    if($PrepararSemAbrir){Write-Output $pair;exit 0}
    $manifestPath=Join-Path $package 'previa-manifesto.json'
    $withQueue=$false
    $withFrustum=$false
    $withHalo=$false
    if(Test-Path -LiteralPath $manifestPath -PathType Leaf) {
        $manifest=Get-Content -LiteralPath (RealFile $manifestPath) -Raw | ConvertFrom-Json
        if($manifest.tipo -cmatch '^previa-geral-([0-9]+)$'){
            $withQueue=[int]$Matches[1] -ge 19
            $withFrustum=[int]$Matches[1] -ge 23
            $withHalo=($manifest.snapshot_halo_qa -is [bool] -and $manifest.snapshot_halo_qa)
        }
    }
    foreach($name in @('TECHCRAFT_END_NAVIO_NOVOS_MUNDOS','TECHCRAFT_END_NAVIO_EXIGIR','TECHCRAFT_NASCENTES_NOVO_MUNDO','TECHCRAFT_SNAPSHOT_ANTIGO','TECHCRAFT_MEDIR_SNAPSHOT','TECHCRAFT_ECOSSISTEMA','TEXTURAS_MINECRAFT','DADOS_MINECRAFT')) {
        Remove-Item -LiteralPath ('Env:'+$name) -ErrorAction SilentlyContinue
    }
    $env:TECHCRAFT_JAVA_REF=$jar
    $env:TECHCRAFT_UPDATE_URL='off'
    $order=if($PrimeiroB){@('B','A')}else{@('A','B')}
    foreach($mode in $order) {
        if((Get-FileHash -LiteralPath $exe).Hash -cne $exeSha -or
           (Get-FileHash -LiteralPath $jar).Hash -cne $javaSha){throw 'Executavel ou Java mudou entre A e B.'}
        $root=Join-Path $pair $mode
        $env:TECHCRAFT_QA_MALHA_AB_ROOT=$root
        $env:TECHCRAFT_QA_MALHA_AB_MODE=$mode
        $env:TECHCRAFT_MALHA_PARCIAL=if($mode -ceq 'B'){'1'}else{$null}
        $env:TECHCRAFT_ENTITY_FACE_ARRAY=if($mode -ceq 'B'){'1'}else{$null}
        $env:TECHCRAFT_PERF_HUD_EXATO=if($mode -ceq 'B'){'1'}else{$null}
        $env:TECHCRAFT_PERF_VISIBLE_QUEUE=if($withQueue -and $mode -ceq 'B'){'1'}else{$null}
        $env:TECHCRAFT_PERF_FRUSTUM_MASK=if($withFrustum -and $mode -ceq 'B'){'1'}else{$null}
        $env:TECHCRAFT_PERF_SNAPSHOT_HALO=if($withHalo -and $mode -ceq 'B'){'1'}else{$null}
        if($ProvarProcesso){
            $proof=@(Invoke-GeralProcessProof $package $exe $root "M-$mode")
            $proof|Write-Output
            if($withHalo){
                $want=if($mode -ceq 'B'){'1'}else{'0'}
                if(-not ($proof -cmatch ("SNAPSHOT_HALO_SCOPE enabled="+$want+" measurement=1")) -or
                   -not ($proof -cmatch 'SNAPSHOT_HALO_PROCESS_DISPATCH_OK resident=1 missing=1 exact=2')){
                    throw "Binding ou dispatch halo $mode falhou."
                }
            }
            continue
        }
        Write-Host "Bancada ${mode}: aguarde as 12 edicoes automaticas. Nao mova a camera. Feche o jogo quando o titulo indicar medicao pronta."
        $game=Start-GeralGame $package $exe $root "M-$mode"
        if($game.ExitCode -ne 0){throw "Bancada $mode encerrou com erro."}
        $report=Join-Path $root 'resultado-malha.txt'
        $arrayExpected=if($mode -ceq 'B'){'faces_array=1'}else{'faces_array=0'}
        $hudExpected=if($mode -ceq 'B'){'hud_exato=1'}else{'hud_exato=0'}
        if(-not (Test-Path -LiteralPath $report -PathType Leaf)){throw "Bancada $mode nao gravou relatorio."}
        $lines=@(Get-Content -LiteralPath $report)
        if ($withQueue) {
            $visibleExpected=if($mode -ceq 'B'){'visible_queue=1'}else{'visible_queue=0'}
            if($lines -cnotcontains $visibleExpected){throw "Bancada $mode não confirmou fila de visibilidade."}
        }
        if($withFrustum){
            $frustumExpected=if($mode -ceq 'B'){'frustum_mask=1'}else{'frustum_mask=0'}
            if($lines -cnotcontains $frustumExpected){throw "Bancada $mode não confirmou o frustum de seis planos."}
        }
        if($withHalo){
            $haloExpected=if($mode -ceq 'B'){'snapshot_halo=1'}else{'snapshot_halo=0'}
            if($lines -cnotcontains $haloExpected){throw "Bancada $mode não confirmou halo residente."}
            $halo=@($lines | Where-Object {$_ -cmatch '^SNAPSHOT_HALO_APP composite=1 total=[0-9]+ resident=[0-9]+ direct=[0-9]+ missing=[0-9]+ legacy=[0-9]+ resident_samples=[0-9]+ resident_p50_ms=[0-9]+\.[0-9]{3} resident_p95_ms=[0-9]+\.[0-9]{3}$'})
            if($halo.Count -ne 1){throw "Bancada $mode não gravou contadores de captura."}
            $m=[regex]::Match($halo[0],'total=(\d+) resident=(\d+) direct=(\d+) missing=(\d+) legacy=(\d+) resident_samples=(\d+)')
            if(!$m.Success){throw "Bancada $mode não tem contadores válidos."}
            $total=[long]$m.Groups[1].Value;$resident=[long]$m.Groups[2].Value;$direct=[long]$m.Groups[3].Value
            $missing=[long]$m.Groups[4].Value;$legacy=[long]$m.Groups[5].Value;$samples=[long]$m.Groups[6].Value
            $expectedDirect=if($mode -ceq 'B'){$resident}else{0}
            if($resident -le 0 -or $samples -le 0 -or $samples -gt $resident -or $total -ne ($resident+$missing) -or $direct -ne $expectedDirect -or $legacy -ne ($total-$direct)){throw "Bancada $mode contagem real de halo inválida."}
            Write-Output $halo[0]
        }
        $steady=@($lines | Where-Object {$_ -cmatch '^HUD_F3_STEADY_OK samples=120 warmup=60 cpu_hud_p50_ms=[0-9]+\.[0-9]{3} cpu_hud_p95_ms=[0-9]+\.[0-9]{3} interval_p50_ms=[0-9]+\.[0-9]{3} interval_p95_ms=[0-9]+\.[0-9]{3}$'})
        if($lines -cnotcontains 'MESH_AB_RUN_OK edits=12 final_air=1' -or
            $lines -cnotcontains $arrayExpected -or $lines -cnotcontains $hudExpected -or $steady.Count -ne 1) {
            throw "Bancada $mode nao terminou as 12 edicoes e amostras F3. Nenhum resultado parcial sera comparado."
        }
    }
    if($ProvarProcesso){Write-Output "GENERAL_LAUNCH_ENTRY_M_OK modes=2";exit 0}
    $stampA=@(Get-Content -LiteralPath (Join-Path $a 'resultado-malha.txt') | Where-Object {$_ -like 'Bonito raio 6 sombra 1280*'})
    $stampB=@(Get-Content -LiteralPath (Join-Path $b 'resultado-malha.txt') | Where-Object {$_ -like 'Bonito raio 6 sombra 1280*'})
    if($stampA.Count -ne 1 -or $stampB.Count -ne 1 -or $stampA[0] -cne $stampB[0]){
        throw 'As cenas iniciais, resolucao ou modo de apresentacao A/B divergiram. Nao compare os tempos.'
    }
    $gpuA=@(Get-Content -LiteralPath (Join-Path $a 'resultado-malha.txt') | Where-Object {$_ -cmatch '^GPU_AB_IDENTITY '})
    $gpuB=@(Get-Content -LiteralPath (Join-Path $b 'resultado-malha.txt') | Where-Object {$_ -cmatch '^GPU_AB_IDENTITY '})
    if($gpuA.Count -ne 1 -or $gpuB.Count -ne 1 -or $gpuA[0] -cne $gpuB[0]){
        throw 'Adaptador, driver ou atlas A/B divergiram ou não foram registrados. Não compare os tempos.'
    }
    $limits=[regex]::Match($gpuA[0],' max_layers=(\d+) required_layers=(\d+) allocated_layers=(\d+)$')
    if(-not $limits.Success -or [int]$limits.Groups[2].Value -gt [int]$limits.Groups[3].Value -or
       [int]$limits.Groups[3].Value -gt [int]$limits.Groups[1].Value){throw 'Limite de atlas inconsistente.'}
    Write-Host $gpuA[0]
    Write-Host "A/B pronto. Resultados: $pair"
    Write-Output 'MESH_AB_PAIR_OK completed=2'
    exit 0
} catch {
    Write-Host $_.Exception.Message
    exit 1
}
