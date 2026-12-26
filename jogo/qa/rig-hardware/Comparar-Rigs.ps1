$ErrorActionPreference='Stop'
Set-Location $PSScriptRoot
$env:ASTRA_HARDWARE_BENCH='1'
$env:WGPU_BACKEND='dx12'
$env:TECHCRAFT_UPDATE_URL='off'
$env:TEXTURAS_MINECRAFT='off'
$env:DADOS_MINECRAFT='off'
$env:SONS_MINECRAFT='off'
$env:JOGO_SEM_PAUSA='1'
$env:RUST_MIN_STACK='33554432'
Remove-Item Env:ASTRA_PORTRAIT -ErrorAction SilentlyContinue
Remove-Item Env:ASTRA_RGBA -ErrorAction SilentlyContinue
$log=Join-Path $PSScriptRoot 'resultado-rigs.txt'
"TechCraft - comparador isolado em GPU discreta; 1280x720; tempo CPU+GPU espera; nao e FPS do mundo completo." | Set-Content -Encoding utf8 $log
foreach($rig in @('marfim','limo')){
  $env:ASTRA_STAGE=Join-Path $PSScriptRoot $rig
  $test="render::$rig" + '::benchmark::' + $rig + '_offscreen'
  & .\TechCraft-Rig-Perf.exe $test --exact --ignored --nocapture --test-threads=1 2>&1 | Tee-Object -FilePath $log -Append
  if($LASTEXITCODE -ne 0){throw "Comparador $rig nao terminou. Confira se a GPU dedicada DX12 esta ativa."}
  if(!(Select-String -Path $log -Pattern ("RIG_HARDWARE_"+$rig.ToUpperInvariant()+"_FINAL") -Quiet)){throw "Resultado incompleto $rig"}
}
Write-Host "Concluido: $log"
