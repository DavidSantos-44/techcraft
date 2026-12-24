param([Parameter(Mandatory=$true)][string]$NormalExe,[Parameter(Mandatory=$true)][string]$QaExe,[ValidateSet(64,65)][int]$ExpectedCam=65)
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot 'Liga-Raiz-Geral.ps1')
$base=Join-Path ([IO.Path]::GetTempPath()) ('tc-astra-dual-'+[guid]::NewGuid().ToString('N'))
$pkg=Join-Path $base 'package';$out=Join-Path $base 'out'
New-Item -ItemType Directory -Path @($pkg,$out)|Out-Null
$exe=Join-Path $pkg 'TechCraft-Visual-B.exe';$qaExeFile=Join-Path $pkg 'TechCraft-QA.exe'
Copy-Item -LiteralPath $NormalExe -Destination $exe;Copy-Item -LiteralPath $QaExe -Destination $qaExeFile
$a=(Get-FileHash $exe).Hash;$b=(Get-FileHash $qaExeFile).Hash
if($a -ieq $b){throw 'Dois executáveis iguais não isolam Astra.'}
$manifest=Join-Path $pkg 'previa-manifesto.json'
$m=@{tipo='previa-geral-26';fonte='0123456789012345678901234567890123456789';sha256=$a;sha256_qa=$b}
$m|ConvertTo-Json|Set-Content -LiteralPath $manifest -Encoding utf8
$pair=Join-Path $pkg ('malha-ab-'+[guid]::NewGuid().ToString('N'))
$roots=@{T=(Join-Path $pkg 'qa-end-nativo');N=(Join-Path $pkg 'mundo-livre');S=(Join-Path $pkg 'mundo-nascentes-piloto');'M-A'=(Join-Path $pair 'A');'M-B'=(Join-Path $pair 'B')}
$controls=@{}
foreach($mode in @('T','N','S','M-A','M-B')){
    $root=$roots[$mode];$world=Join-Path $root 'mundos/controle'
    New-Item -ItemType Directory -Path $world -Force|Out-Null
    Set-Content -LiteralPath (Join-Path $root 'atualizador.txt') -Value 'off' -Encoding ascii -NoNewline
    $save=Join-Path $world 'mundo.dvxl';Set-Content -LiteralPath $save -Value 'controle imutável' -Encoding utf8 -NoNewline
    $controls[$save]=(Get-FileHash $save).Hash
}
foreach($spec in @(@('qa-astra-root.txt',"TECHCRAFT QA ASTRA ROOT 1`n"),@('qa-end-procedural.txt',"TECHCRAFT QA END PROCEDURAL 1`n"))){
    [IO.File]::WriteAllBytes((Join-Path $roots.T $spec[0]),[Text.Encoding]::UTF8.GetBytes($spec[1]))
}
foreach($slug in @('qa-camara-da-patina','qa-cidade-do-silencio','qa-end-procedural')){
    $scene=Join-Path $roots.T ('mundos/'+$slug);New-Item -ItemType Directory -Path $scene|Out-Null
    foreach($name in @('meta.cfg','mundo.dvxl')){
        $p=Join-Path $scene $name;Set-Content -LiteralPath $p -Value 'fixture de identidade, não é save jogável' -Encoding utf8 -NoNewline
        $controls[$p]=(Get-FileHash $p).Hash
    }
}
$jar=Join-Path $base 'java-fixture.jar';Set-Content -LiteralPath $jar -Value 'fixture hash' -Encoding ascii -NoNewline
$j=(Get-FileHash $jar).Hash;$s=(Get-FileHash (Join-Path $roots['M-A'] 'mundos/controle/mundo.dvxl')).Hash
@("save_inicial_sha256=$s","exe_sha256=$a","java_sha256=$j","ordem=AB")|Set-Content -LiteralPath (Join-Path $pair 'identidade.txt') -Encoding ascii
function Mode([string]$mode){
    Clear-GeralLaunchRoot
    Get-ChildItem Env:|Where-Object {$_.Name -like 'TECHCRAFT_QA_*'}|ForEach-Object {Remove-Item -LiteralPath ('Env:'+$_.Name)}
    foreach($key in @('TECHCRAFT_END_NAVIO_NOVOS_MUNDOS','TECHCRAFT_END_NAVIO_EXIGIR','TECHCRAFT_NASCENTES_NOVO_MUNDO','TECHCRAFT_MALHA_PARCIAL','TECHCRAFT_ENTITY_FACE_ARRAY','TECHCRAFT_PERF_HUD_EXATO','TECHCRAFT_PERF_VISIBLE_QUEUE','TECHCRAFT_PERF_FRUSTUM_MASK')){Remove-Item -LiteralPath ('Env:'+$key) -ErrorAction SilentlyContinue}
    $env:TECHCRAFT_UPDATE_URL='off';$env:TECHCRAFT_JAVA_REF=$jar
    $root=$roots[$mode]
    switch -CaseSensitive ($mode){
        T{$env:TECHCRAFT_QA_END_NATIVO_ROOT=$root;$env:TECHCRAFT_QA_PHANTOM_ROOT=$root;$env:TECHCRAFT_QA_PHANTOM_TIMING='1';$env:TECHCRAFT_QA_PHANTOM_NATURAL='1';$env:TECHCRAFT_QA_ICONES='1'}
        N{$env:TECHCRAFT_END_NAVIO_NOVOS_MUNDOS='1';$env:TECHCRAFT_END_NAVIO_EXIGIR='1'}
        S{$env:TECHCRAFT_NASCENTES_NOVO_MUNDO='1'}
        {$_ -cin @('M-A','M-B')}{$env:TECHCRAFT_QA_MALHA_AB_ROOT=$root;$env:TECHCRAFT_QA_MALHA_AB_MODE=if($mode -ceq 'M-A'){'A'}else{'B'};if($mode -ceq 'M-B'){foreach($k in @('TECHCRAFT_MALHA_PARCIAL','TECHCRAFT_ENTITY_FACE_ARRAY','TECHCRAFT_PERF_HUD_EXATO','TECHCRAFT_PERF_VISIBLE_QUEUE','TECHCRAFT_PERF_FRUSTUM_MASK')){Set-Item -LiteralPath ('Env:'+$k) -Value '1'}}}
    }
}
$count=0
function Raw([string]$bin,[string]$cwd){
    $script:count++;$stdout=Join-Path $out "out-$script:count.txt";$stderr=Join-Path $out "err-$script:count.txt"
    $p=Start-Process -FilePath $bin -WorkingDirectory $cwd -ArgumentList '--techcraft-launch-root-check' -Wait -PassThru -RedirectStandardOutput $stdout -RedirectStandardError $stderr
    return @{code=$p.ExitCode;stdout=(Get-Content $stdout -Raw);stderr=(Get-Content $stderr -Raw)}
}
function Refuse([string]$bin,[string]$cwd,[string]$reason){
    $r=Raw $bin $cwd;if($r.code -ne 1 -or $r.stderr -cnotmatch "TECHCRAFT_LAUNCH_ROOT_REFUSED $reason"){throw "Recusa ausente: $reason $($r.stderr)"}
}
try{
    foreach($mode in @('T','N','S','M-A','M-B')){
        Mode $mode;$root=$roots[$mode];$stdout=Join-Path $out "mode-$mode.txt";$stderr=Join-Path $out "mode-$mode.err"
        $p=Start-GeralGame $pkg $exe $root $mode -CheckProcess -Stdout $stdout -Stderr $stderr
        $line=Get-Content $stdout -Raw;Write-Output $line
        $profile=if($mode -ceq 'T'){"cam=$ExpectedCam cts=6 books=15 recipe=1000"}else{'cam=0 cts=0 books=0 recipe=0'}
        $digest=if($mode -ceq 'T'){$b}else{$a}
        if($p.ExitCode -ne 0 -or $line -cnotmatch "TECHCRAFT_LAUNCH_ROOT_OK mode=$mode root=" -or $line -cnotmatch "ASTRA_PROFILE_PROBE $profile"){throw "Modo $mode perfil incorreto."}
        if((Get-Content (Join-Path $root 'techcraft-geral-root.txt') -Raw) -notmatch "exe_sha256=$digest"){throw 'Marker não vinculou o exe escolhido.'}
    }
    # Processo real: binário errado é recusado independentemente do launcher.
    Mode T;Set-GeralLaunchRoot $pkg $exe $roots.T 'T';Refuse $exe $roots.T 'Flags'
    foreach($mode in @('N','S','M-A','M-B')){Mode $mode;Set-GeralLaunchRoot $pkg $exe $roots[$mode] $mode;Refuse $qaExeFile $roots[$mode] 'Flags'}
    Clear-GeralLaunchRoot;Refuse $qaExeFile $pkg 'Flags'
    Mode T;Set-GeralLaunchRoot $pkg $exe $roots.T 'T'
    $marker=Join-Path $roots.T 'qa-astra-root.txt';$old=[IO.File]::ReadAllBytes($marker)
    [IO.File]::WriteAllText($marker,'forjado');Refuse $qaExeFile $roots.T 'Marker';[IO.File]::WriteAllBytes($marker,$old)
    $scene=Join-Path $roots.T 'mundos/qa-cidade-do-silencio/meta.cfg';Move-Item $scene ($scene+'.held');Refuse $qaExeFile $roots.T 'Path';Move-Item ($scene+'.held') $scene
    $m.sha256_qa=$a;$m|ConvertTo-Json|Set-Content -LiteralPath $manifest -Encoding utf8;Refuse $qaExeFile $roots.T 'Manifest'
    $m.sha256_qa=('f'*64);$m|ConvertTo-Json|Set-Content -LiteralPath $manifest -Encoding utf8;Refuse $qaExeFile $roots.T 'Manifest'
    $m.Remove('sha256_qa');$m|ConvertTo-Json|Set-Content -LiteralPath $manifest -Encoding utf8;Refuse $qaExeFile $roots.T 'Flags'
    foreach($path in $controls.Keys){if((Get-FileHash $path).Hash -ine $controls[$path]){throw 'Save/controle modificado.'}}
    foreach($root in $roots.Values){if(Test-Path (Join-Path $root 'jogo.log')){throw 'Log de gameplay criado.'}}
    if(Test-Path (Join-Path $pkg 'jogo.log')){throw 'Log no pacote.'}
    Write-Output 'ASTRA_DUAL_PROCESS_OK modes=5 swapped=5 direct=1 marker=1 scene=1 manifest=3 controls=11 saves=0 logs=0'
}finally{Clear-GeralLaunchRoot;Remove-Item -LiteralPath $base -Recurse -Force}
