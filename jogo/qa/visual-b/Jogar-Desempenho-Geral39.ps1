param([switch]$CheckOnly)
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot 'Liga-Raiz-Geral.ps1')
. (Join-Path $PSScriptRoot 'Resolve-Java-Geral39.ps1')
$package=Geral-Real $PSScriptRoot $true
$normal=Geral-Real (Join-Path $package 'TechCraft.exe') $false
$manifest=Geral-Manifest $package $normal 'N'
if($manifest.tipo -cnotin @('previa-geral-39','previa-geral-40','previa-geral-41','previa-geral-42','previa-geral-43','previa-geral-44','previa-geral-45') -or $manifest.qa_connectivity_map_ab -ne $true){throw 'Bancada K não declarada.'}
$java=Resolve-Geral39Java $package -CheckOnly:$CheckOnly
if(-not $java){throw 'Bancada K exige o JAR da sua instalação Java.'}
$perf=Select-GeralExecutable $package $normal 'M-B'
$helper=Join-Path $package 'Jogar-Malha-Mapa-AB.ps1'
$prep=Join-Path $package 'Preparar-Malha.exe'
Assert-GeralHelper $package $helper 'malha_map_helper_sha256' $manifest
Assert-GeralHelper $package $prep 'malha_preparador_sha256' $manifest
if($CheckOnly){Write-Output ('G39_K_ENTRY_OK '+[IO.Path]::GetFileName($perf));return}
& powershell.exe -NoProfile -ExecutionPolicy Bypass -File $helper -GameExe $normal -SceneExe $prep -JavaJar $java
if($LASTEXITCODE -ne 0){throw "Bancada encerrada com erro $LASTEXITCODE."}
