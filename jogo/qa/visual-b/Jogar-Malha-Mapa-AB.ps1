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
    $manifest=Geral-Manifest $package $exe
    $runExe=Select-GeralExecutable $package $exe 'M-B'
        if($manifest.tipo -cnotin @('previa-geral-31','previa-geral-37','previa-geral-38','previa-geral-39','previa-geral-40','previa-geral-41','previa-geral-42','previa-geral-43','previa-geral-44','previa-geral-45') -or $manifest.qa_connectivity_map_ab -isnot [bool] -or -not $manifest.qa_connectivity_map_ab){throw 'K0/K1 exige capability Geral37 QA.'}
        Assert-GeralHelper $package (Join-Path $package "Jogar-Malha-Mapa-AB.ps1") 'malha_map_helper_sha256' $manifest
        Assert-GeralHelper $package $scene 'malha_preparador_sha256' $manifest
    $pair0=Join-Path $package ('malha-ab-'+[Guid]::NewGuid().ToString('N'))
    $pair1=Join-Path $package ('malha-ab-'+[Guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path @($pair0,$pair1) | Out-Null
    $a=Join-Path $pair0 'B'
    $b=Join-Path $pair1 'B'
    Get-ChildItem Env: | Where-Object {$_.Name -like 'TECHCRAFT_QA_*'} |
        ForEach-Object {Remove-Item -LiteralPath ('Env:'+$_.Name)}
    if (@(Get-ChildItem Env: | Where-Object {$_.Name -like 'TECHCRAFT_QA_*'}).Count -ne 0) { throw 'QA herdado na preparação M.' }
    Write-Output 'MESH_AB_SCOPE_CLEAN_OK qa=0 shulker=0'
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
        if((Geral-FileHash -LiteralPath $file.FullName).Hash -cne (Geral-FileHash -LiteralPath $copy).Hash){throw 'Copia A/B nao e identica.'}
    }
    $save=@($filesA | Where-Object Name -eq 'mundo.dvxl')
    if($save.Count -ne 1){throw 'Bancada exige um unico save.'}
    $exeSha=(Geral-FileHash -LiteralPath $runExe).Hash
    $javaSha=(Geral-FileHash -LiteralPath $jar).Hash
    foreach($parent in @($pair0,$pair1)) { @(("save_inicial_sha256="+(Geral-FileHash -LiteralPath $save[0].FullName).Hash),
      ("exe_sha256="+$exeSha),
      ("java_sha256="+$javaSha),
      ("ordem="+$(if($PrimeiroB){'BA'}else{'AB'}))) | Set-Content -LiteralPath (Join-Path $parent 'identidade.txt') -Encoding ascii }
    [IO.File]::WriteAllText((Join-Path $b 'qa-connectivity-map-root.txt'),"TECHCRAFT QA CONNECTIVITY MAP ROOT 1`n",[Text.UTF8Encoding]::new($false))
    Write-Output 'CONNECTIVITY_MAP_COPY_OK identical=1 fresh=2 updater=off'
    if($PrepararSemAbrir){Write-Output $pair0;Write-Output $pair1;exit 0}
    $manifestPath=Join-Path $package 'previa-manifesto.json'
    $withQueue=$false
    $withFrustum=$false
    if(Test-Path -LiteralPath $manifestPath -PathType Leaf) {
        $manifest=Get-Content -LiteralPath (RealFile $manifestPath) -Raw | ConvertFrom-Json
        if($manifest.tipo -cmatch '^previa-geral-([0-9]+)$'){
            $withQueue=[int]$Matches[1] -ge 19
            $withFrustum=[int]$Matches[1] -ge 23
        }
    }
    foreach($name in @('TECHCRAFT_END_NAVIO_NOVOS_MUNDOS','TECHCRAFT_END_NAVIO_EXIGIR','TECHCRAFT_NASCENTES_NOVO_MUNDO','TECHCRAFT_SNAPSHOT_ANTIGO','TECHCRAFT_MEDIR_SNAPSHOT','TECHCRAFT_ECOSSISTEMA','TEXTURAS_MINECRAFT','DADOS_MINECRAFT')) {
        Remove-Item -LiteralPath ('Env:'+$name) -ErrorAction SilentlyContinue
    }
    $env:TECHCRAFT_JAVA_REF=$jar
    $env:TECHCRAFT_UPDATE_URL='off'
    $order=if($PrimeiroB){@('B','A')}else{@('A','B')}
    foreach($mode in $order) {
        if((Geral-FileHash -LiteralPath $runExe).Hash -cne $exeSha -or
           (Geral-FileHash -LiteralPath $jar).Hash -cne $javaSha){throw 'Executavel ou Java mudou entre A e B.'}
        $root=if($mode -ceq 'A'){$a}else{$b}
        $env:TECHCRAFT_QA_MALHA_AB_ROOT=$root
        $env:TECHCRAFT_QA_MALHA_AB_MODE='B'
        $env:TECHCRAFT_QA_CONNECTIVITY_MAP=if($mode -ceq 'B'){'1'}else{$null}
        $env:TECHCRAFT_QA_CONNECTIVITY_MAP_ROOT=if($mode -ceq 'B'){$root}else{$null}
        $env:TECHCRAFT_MALHA_PARCIAL='1'
        $env:TECHCRAFT_ENTITY_FACE_ARRAY='1'
        $env:TECHCRAFT_PERF_HUD_EXATO='1'
        $env:TECHCRAFT_PERF_VISIBLE_QUEUE='1'
        $env:TECHCRAFT_PERF_FRUSTUM_MASK='1'
        if($ProvarProcesso){
            $proof=@(Invoke-GeralProcessProof $package $exe $root 'M-B')
            $proof|Write-Output
            $expected=if($mode -ceq 'B'){'CONNECTIVITY_MAP_SCOPE_OK enabled=1'}else{'CONNECTIVITY_MAP_SCOPE_OK enabled=0'}
            if(($proof -join "`n") -cnotmatch [regex]::Escape($expected) -or ($proof -join "`n") -cnotmatch 'MESH_BITSET_SCOPE_OK enabled=0'){throw 'Escopo mapa incorreto ou bitset ativo.'}
            continue
        }
        $label=if($mode -ceq 'B'){'K1 (map cache)'}else{'K0 (referencia)'}
        Write-Host "Bancada ${label}: aguarde as 12 edicoes automaticas. Nao mova a camera. Feche o jogo quando o titulo indicar medicao pronta."
        $game=Start-GeralGame $package $exe $root 'M-B'
        if($game.ExitCode -ne 0){throw "Bancada $mode encerrou com erro."}
        $report=Join-Path $root 'resultado-malha.txt'
        $arrayExpected='faces_array=1'
        $hudExpected='hud_exato=1'
        if(-not (Test-Path -LiteralPath $report -PathType Leaf)){throw "Bancada $mode nao gravou relatorio."}
        $lines=@(Get-Content -LiteralPath $report)
        if ($withQueue) {
            $visibleExpected='visible_queue=1'
            if($lines -cnotcontains $visibleExpected){throw "Bancada $mode não confirmou fila de visibilidade."}
        }
        if($withFrustum){
            $frustumExpected='frustum_mask=1'
            if($lines -cnotcontains $frustumExpected){throw "Bancada $mode não confirmou o frustum de seis planos."}
        }
        $steady=@($lines | Where-Object {$_ -cmatch '^HUD_F3_STEADY_OK samples=120 warmup=60 cpu_hud_p50_ms=[0-9]+\.[0-9]{3} cpu_hud_p95_ms=[0-9]+\.[0-9]{3} interval_p50_ms=[0-9]+\.[0-9]{3} interval_p95_ms=[0-9]+\.[0-9]{3}$'})
        if($lines -cnotcontains 'MESH_AB_RUN_OK edits=12 final_air=1' -or
            $lines -cnotcontains $(if($mode -ceq 'B'){'connectivity_map=1'}else{'connectivity_map=0'}) -or $lines -cnotcontains 'mesh_bitset=0' -or
            $lines -cnotcontains $arrayExpected -or $lines -cnotcontains $hudExpected -or $steady.Count -ne 1) {
            throw "Bancada $mode nao terminou as 12 edicoes e amostras F3. Nenhum resultado parcial sera comparado."
        }
    }
    if($ProvarProcesso){Write-Output "CONNECTIVITY_MAP_PAIR_PROCESS_OK roots=2 enabled=1 disabled=1 writes=0";exit 0}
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
    Write-Host "K0/K1 pronto. Resultados: $a e $b"
    Write-Output 'CONNECTIVITY_MAP_PAIR_OK completed=2'
    exit 0
} catch {
    Write-Host $_.Exception.Message
    exit 1
}
