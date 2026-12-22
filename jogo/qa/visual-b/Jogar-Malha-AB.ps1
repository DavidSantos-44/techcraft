# Auxiliar da futura prévia geral, não distribui nem duplica o jogo.
# O lançador geral resolve o Java local e passa os dois executáveis verificados.
param(
    [Parameter(Mandatory=$true)][string]$GameExe,
    [Parameter(Mandatory=$true)][string]$SceneExe,
    [Parameter(Mandatory=$true)][string]$JavaJar,
    [switch]$PrepararSemAbrir,
    [switch]$PrimeiroB,
    [switch]$Bundle
)
$ErrorActionPreference='Stop'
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
    $exe=RealFile $GameExe
    $scene=RealFile $SceneExe
    $jar=RealFile $JavaJar
    # A ferramenta e o jogo pertencem ao pacote; o JAR pode estar em outro
    # disco, mas só é lido em runtime por referência local.
    foreach($file in @($exe,$scene)) {
        if((Split-Path -Parent $file) -ine $package){throw 'Use os executaveis do mesmo pacote geral.'}
    }
    if([IO.Path]::GetExtension($jar) -ine '.jar'){throw 'Referencia Java invalida.'}
    $pair=Join-Path $package ('malha-ab-'+[Guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $pair | Out-Null
    $a=Join-Path $pair 'A'
    $b=Join-Path $pair 'B'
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
      ("frente="+$(if($Bundle){'bundle'}else{'malha'})),
      ("ordem="+$(if($PrimeiroB){'BA'}else{'AB'}))) | Set-Content -LiteralPath (Join-Path $pair 'identidade.txt') -Encoding ascii
    Write-Output 'MESH_AB_COPY_OK identical=1 fresh=2 updater=off'
    if($PrepararSemAbrir){Write-Output $pair;exit 0}
    Get-ChildItem Env: | Where-Object {$_.Name -like 'TECHCRAFT_QA_*' -or $_.Name -like 'TECHCRAFT_PERF_*'} |
        ForEach-Object {Remove-Item -LiteralPath ('Env:'+$_.Name)}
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
        $env:TECHCRAFT_MALHA_PARCIAL=if(!$Bundle -and $mode -ceq 'B'){'1'}else{$null}
        $env:TECHCRAFT_QA_BUNDLE_AB=if($Bundle){'1'}else{$null}
        $env:TECHCRAFT_PERF_DRAW_BUNDLE=if($Bundle -and $mode -ceq 'B'){'1'}else{$null}
        if($Bundle){Write-Host "Bundle ${mode}: aguarde 60 quadros de aquecimento e 120 amostras. Nao mova a camera. Feche quando o titulo indicar medicao pronta."}else{Write-Host "Bancada ${mode}: aguarde as 12 edicoes automaticas. Nao mova a camera. Feche o jogo quando o titulo indicar medicao pronta."}
        $game=Start-Process -FilePath $exe -WorkingDirectory $root -Wait -PassThru
        if($game.ExitCode -ne 0){throw "Bancada $mode encerrou com erro."}
        $report=Join-Path $root 'resultado-malha.txt'
        $marker=if($Bundle){'BUNDLE_AB_RUN_OK samples=120 warmup=60'}else{'MESH_AB_RUN_OK edits=12 final_air=1'}
        if(-not (Test-Path -LiteralPath $report -PathType Leaf) -or
            -not ((Get-Content -LiteralPath $report) -ccontains $marker)) {
            throw "Bancada $mode nao terminou a medicao. Nenhum resultado parcial sera comparado."
        }
    }
    $stampA=@(Get-Content -LiteralPath (Join-Path $a 'resultado-malha.txt') | Where-Object {$_ -like 'Bonito raio 6 sombra 1280*'})
    $stampB=@(Get-Content -LiteralPath (Join-Path $b 'resultado-malha.txt') | Where-Object {$_ -like 'Bonito raio 6 sombra 1280*'})
    if($stampA.Count -ne 1 -or $stampB.Count -ne 1 -or $stampA[0] -cne $stampB[0]){
        throw 'As cenas iniciais, resolucao ou modo de apresentacao A/B divergiram. Nao compare os tempos.'
    }
    if($Bundle){
        $uncappedA=@(Get-Content -LiteralPath (Join-Path $a 'resultado-malha.txt') | Where-Object {$_ -like 'uncapped=*'})
        $uncappedB=@(Get-Content -LiteralPath (Join-Path $b 'resultado-malha.txt') | Where-Object {$_ -like 'uncapped=*'})
        if($uncappedA.Count -ne 1 -or $uncappedB.Count -ne 1 -or $uncappedA[0] -cne $uncappedB[0]){
            throw 'Modo de apresentacao A/B divergente.'
        }
    }
    Write-Host "A/B pronto. Resultados: $pair"
    if($Bundle){Write-Output 'BUNDLE_AB_PAIR_OK completed=2'}else{Write-Output 'MESH_AB_PAIR_OK completed=2'}
    exit 0
} catch {
    Write-Host $_.Exception.Message
    exit 1
}
