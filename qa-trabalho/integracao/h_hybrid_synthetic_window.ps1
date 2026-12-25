param([Parameter(Mandatory=$true)][string]$Exe,[Parameter(Mandatory=$true)][string]$Prep,[Parameter(Mandatory=$true)][string]$Workspace)
$ErrorActionPreference='Stop'
$base=Join-Path $env:RUNNER_TEMP ('tc-h-window-'+[guid]::NewGuid().ToString('N'))
$package=Join-Path $base 'package'
New-Item -ItemType Directory -Path $package -Force|Out-Null
try{
  $visual=Join-Path $Workspace 'jogo/qa/visual-b'
  foreach($f in @('Liga-Raiz-Geral.ps1','Resolve-Java-Geral39.ps1','Jogar-Luz-AB.ps1')){Copy-Item -LiteralPath (Join-Path $visual $f) $package}
  . (Join-Path $package 'Liga-Raiz-Geral.ps1')
  $h=Join-Path $package 'TechCraft-LightHybrid.exe';Copy-Item -LiteralPath $Exe $h
  Copy-Item -LiteralPath $Prep (Join-Path $package 'Preparar-Malha.exe')
  [IO.File]::WriteAllText((Join-Path $package 'TechCraft.exe'),'synthetic normal identity never executed')
  function Hash($n){(Geral-FileHash -LiteralPath (Join-Path $package $n)).Hash.ToLowerInvariant()}
  @{tipo='previa-geral-42';fonte=$env:GITHUB_SHA;sha256=(Hash 'TechCraft.exe');sha256_light_hybrid=(Hash 'TechCraft-LightHybrid.exe');light_hybrid_helper_sha256=(Hash 'Jogar-Luz-AB.ps1');light_hybrid_preparador_sha256=(Hash 'Preparar-Malha.exe')}|ConvertTo-Json|Set-Content -Encoding utf8 (Join-Path $package 'previa-manifesto.json')
  $jar=Join-Path $base 'g42-h-local-synthetic.jar'
  python (Join-Path $Workspace 'qa-trabalho/integracao/shelf_synthetic_fixture.py') $jar '1.21.8'
  if($LASTEXITCODE -ne 0){throw 'H disposable local catalog fixture failed'}
  $digest=(Geral-FileHash -LiteralPath $jar).Hash
  $env:TECHCRAFT_GERAL_PROVA_ROOT=$package
  $rows=@(& powershell.exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $package 'Jogar-Luz-AB.ps1') -JavaJar $jar -ProvarProcesso 2>&1);$status=$LASTEXITCODE;$rows|Write-Output
  if($status -ne 0 -or -not($rows -cmatch 'LIGHT_HYBRID_PAIR_PROCESS_OK roots=2 enabled=1 disabled=1 writes=0')){throw 'H native process'}
  $pairs=@(Get-ChildItem -LiteralPath $package -Directory -Filter 'reluz-ab-*');if($pairs.Count -ne 1){throw 'H pair count'}
  foreach($which in @('A','B')){
    Get-ChildItem Env:|Where-Object {$_.Name -like 'TECHCRAFT_*' -or $_.Name -in @('TEXTURAS_MINECRAFT','DADOS_MINECRAFT','SONS_MINECRAFT')}|ForEach-Object {Remove-Item -LiteralPath ('Env:'+$_.Name)}
    $root=Join-Path $pairs[0].FullName $which
    $env:TECHCRAFT_GERAL_LAUNCH_MODE='H-'+$which;$env:TECHCRAFT_GERAL_LAUNCH_ROOT=$root;$env:TECHCRAFT_QA_LIGHT_HYBRID_ROOT=$root;$env:TECHCRAFT_JAVA_REF=$jar;$env:TECHCRAFT_UPDATE_URL='off';$env:JOGO_SEM_PAUSA='1'
    Push-Location -LiteralPath $root
    try{$pre=@(& $h '--techcraft-launch-root-check' 2>&1);$prestatus=$LASTEXITCODE;$pre|Write-Output}finally{Pop-Location}
    if($prestatus -ne 0 -or -not($pre -cmatch ('TECHCRAFT_LAUNCH_ROOT_OK mode=H-'+$which))){throw 'H root invalid'}
    $out=Join-Path $base "H-$which-out.txt";$err=Join-Path $base "H-$which-err.txt"
    $proc=Start-Process -FilePath $h -WorkingDirectory $root -RedirectStandardOutput $out -RedirectStandardError $err -PassThru
    try{
      $log=Join-Path $root 'jogo.log';$ok=$false
      for($i=0;$i -lt 90;$i++){
        Start-Sleep -Seconds 1
        if(Test-Path -LiteralPath $log){
          $content=Get-Content -LiteralPath $log -Raw
          if($content.Contains('primeiro frame apresentado')){
            Start-Sleep -Seconds 2;$proc.Refresh();$live=Get-Content -LiteralPath $log -Raw
            if(-not $proc.HasExited -and $live -notmatch 'gpu: erro nao capturado|gpu: device perdido'){$ok=$true};break
          }
        }
        $proc.Refresh();if($proc.HasExited){break}
      }
      if(Test-Path -LiteralPath $log){Get-Content -LiteralPath $log|Write-Output}
      if(-not $ok){foreach($file in @($out,$err)){if(Test-Path -LiteralPath $file){Get-Content -LiteralPath $file|Write-Output}};throw "H first frame $which"}
      if($live -notmatch 'texturas externas: .*g42-h-local-synthetic\.jar carregado:' -or (Geral-FileHash -LiteralPath $jar).Hash -cne $digest){throw "H material not loaded: $which"}
      Write-Output "G42_H_WINDOWS_FIRST_FRAME_OK mode=$which synthetic_local=1"
    }finally{$proc.Refresh();if(-not $proc.HasExited){& taskkill.exe /PID $proc.Id /T /F|Out-Null}}
  }
  if(Get-ChildItem -LiteralPath $package -Recurse -Filter '*.jar' -File){throw 'synthetic asset leaked'}
  Write-Output 'H_SYNTHETIC_WINDOW_PAIR_OK roots=2 real_frames=2 assets_outside_package=1'
}finally{Remove-Item -LiteralPath $base -Recurse -Force -ErrorAction SilentlyContinue}
