param([Parameter(Mandatory=$true)][string]$GameExe,[Parameter(Mandatory=$true)][string]$Fixture)
$ErrorActionPreference='Stop'
$base=Join-Path ([IO.Path]::GetTempPath()) ('tc-end-normal-catalog-'+[guid]::NewGuid().ToString('N'))
$pkg=Join-Path $base 'package';$t=Join-Path $pkg 'qa-end-nativo';$n=Join-Path $pkg 'mundo-livre'
New-Item -ItemType Directory -Path (Join-Path $t 'mundos') -Force|Out-Null
$exe=Join-Path $pkg 'TechCraft-Visual-B.exe';Copy-Item -LiteralPath $GameExe -Destination $exe
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'Jogar-Geral.ps1'),(Join-Path $PSScriptRoot 'Liga-Raiz-Geral.ps1') -Destination $pkg
Set-Content -LiteralPath (Join-Path $pkg 'dot_qa_phantom.exe') -Value 'não executado no N' -Encoding ascii
Set-Content -LiteralPath (Join-Path $t 'atualizador.txt') -Value 'off' -Encoding ascii -NoNewline
foreach($slug in @('qa-texturas-no-mundo','qa-texturas-no-criativo','qa-phantom-relogio','qa-arvores-na-neve','qa-nascente-subterranea')){New-Item -ItemType Directory -Path (Join-Path $t ('mundos/'+$slug))|Out-Null}
$valid=Join-Path $base '1.21.8.jar';$invalid=Join-Path $base 'texturas-sem-catalogo.jar';Copy-Item -LiteralPath $Fixture -Destination $valid
@'
import sys,zipfile
for path,mode in [(sys.argv[1],'a'),(sys.argv[2],'x')]:
    with zipfile.ZipFile(path,mode) as z:
        for n in ('stone','dirt','grass_block_top','grass_block_side','sand','gravel','oak_log','oak_leaves','water_still'):
            z.writestr('assets/minecraft/textures/block/'+n+'.png',b'fixture only; never decoded/rendered')
'@ | python - $valid $invalid
if($LASTEXITCODE -ne 0){throw 'Fixture local não preparada.'}
$hashes=@{valid=(Get-FileHash $valid).Hash;invalid=(Get-FileHash $invalid).Hash}
$oldHome=$env:MINECRAFT_HOME;$oldAppData=$env:APPDATA;$oldUser=$env:USERPROFILE
try{
    # Processo real com o lançador normal, sem preparar/criar raiz.
    $env:TECHCRAFT_JAVA_REF=$valid
    $result=@(& powershell.exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $pkg 'Jogar-Geral.ps1') -MundoNovo -CheckOnly)
    $result|Write-Output
    if($LASTEXITCODE -ne 0 -or $result -cnotcontains 'GENERAL_NEW_WORLD_PREFLIGHT_OK' -or $result -cnotcontains 'END_LOCAL_CATALOG_OK pieces=20 rotations=4' -or (Test-Path $n)){throw 'N preflight real não comprovado.'}
    # Pin válido para texturas, sem NBT; 1.21.1 instalado incompleto,
    # 1.21.8 completo. Sem override, a busca deve tentar o decoder.
    $env:MINECRAFT_HOME=Join-Path $base 'instalacao';$env:APPDATA=Join-Path $base 'appdata';$env:USERPROFILE=Join-Path $base 'perfil'
    $v1=Join-Path $env:MINECRAFT_HOME 'versions/1.21.1/1.21.1.jar';$v8=Join-Path $env:MINECRAFT_HOME 'versions/1.21.8/1.21.8.jar'
    foreach($p in @($v1,$v8)){New-Item -ItemType Directory -Path (Split-Path -Parent $p) -Force|Out-Null}
    Copy-Item -LiteralPath $invalid -Destination $v1;Copy-Item -LiteralPath $valid -Destination $v8
    $pin=Join-Path $pkg 'java-local.json';@{path=$invalid;sha256=$hashes.invalid}|ConvertTo-Json|Set-Content -LiteralPath $pin -Encoding utf8
    $pinHash=(Get-FileHash $pin).Hash;$env:TECHCRAFT_JAVA_REF=$null
    $out=@(& powershell.exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $pkg 'Jogar-Geral.ps1') -MundoNovo -CheckOnly);$out|Write-Output
    if($LASTEXITCODE -ne 0 -or $out -cnotcontains 'END_LOCAL_CATALOG_SOURCE file=1.21.8.jar'){throw 'Pin/1.21.1 inválido não encontrou 1.21.8 local.'}
    Copy-Item -LiteralPath $valid -Destination $v1 -Force
    $out=@(& powershell.exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $pkg 'Jogar-Geral.ps1') -MundoNovo -CheckOnly);$out|Write-Output
    if($LASTEXITCODE -ne 0 -or $out -cnotcontains 'END_LOCAL_CATALOG_SOURCE file=1.21.1.jar'){throw 'Referência 1.21.1 não teve preferência.'}
    # Mesmo índice de texturas, mas não há NBT. Override explícito NÃO
    # pode trocar para as duas instalações válidas disponíveis.
    $env:TECHCRAFT_JAVA_REF=$invalid
    try{& powershell.exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $pkg 'Jogar-Geral.ps1') -MundoNovo -CheckOnly|Write-Output}catch{}
    if($LASTEXITCODE -ne 1 -or (Test-Path $n)){throw 'Preflight aceitou catálogo ausente.'}
    if((Get-FileHash $valid).Hash -cne $hashes.valid -or (Get-FileHash $invalid).Hash -cne $hashes.invalid -or (Test-Path (Join-Path $pkg 'jogo.log'))){throw 'Preflight alterou referência/log.'}
    if((Get-FileHash $pin).Hash -cne $pinHash -or (Get-FileHash $v1).Hash -cne $hashes.valid -or (Get-FileHash $v8).Hash -cne $hashes.valid){throw 'Pin/instalação foram alterados.'}
    Write-Output 'END_N_PREFLIGHT_REAL_OK valid=1 texture_only_refused=1 root_created=0 inputs_unchanged=2 log=0'
    Write-Output 'END_N_AUTO_CATALOG_OK pin_bad=1 installed1218=1 prefer1211=1 explicit_refused=1 unchanged=3'
}finally{$env:TECHCRAFT_JAVA_REF=$null;$env:MINECRAFT_HOME=$oldHome;$env:APPDATA=$oldAppData;$env:USERPROFILE=$oldUser;Remove-Item -LiteralPath $base -Recurse -Force}
# O último executável recusou o catálogo de propósito. Só após TODAS
# as asserções, devolver sucesso ao wrapper de GitHub Actions.
$global:LASTEXITCODE=0
