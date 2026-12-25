# Run only when the player chooses setup; no downloads or modification of Minecraft.
param([string]$Jar,[switch]$CheckOnly)
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot 'Liga-Raiz-Geral.ps1')
. (Join-Path $PSScriptRoot 'Resolve-Java-Geral39.ps1')
$package=Geral-Real $PSScriptRoot $true
if(-not $Jar){
    Add-Type -AssemblyName System.Windows.Forms
    $dialog=New-Object Windows.Forms.OpenFileDialog
    try{
        $dialog.Title='Escolha o JAR original do Minecraft Java (versions/versao/versao.jar)'
        $dialog.Filter='Minecraft Java (*.jar)|*.jar'
        if($dialog.ShowDialog() -ne [Windows.Forms.DialogResult]::OK){return}
        $Jar=$dialog.FileName
    }finally{$dialog.Dispose()}
}
$java=Compatible-G39Jar $Jar
if(-not $java){throw 'JAR incompatível. Escolha a instalação Java original, não textures.zip nem um mod.'}
$zip=[IO.Compression.ZipFile]::OpenRead($java)
try{
    foreach($disc in @('13','cat')){
        if($null -eq $zip.GetEntry("data/minecraft/jukebox_song/$disc.json")){throw 'O arquivo escolhido não contém os dados dos discos. Selecione o JAR original completo.'}
    }
}finally{$zip.Dispose()}
$versionDir=Split-Path -Parent $java
$versions=Split-Path -Parent $versionDir
$installation=Split-Path -Parent $versions
$assets=Join-Path $installation 'assets'
$hasAssets=(Test-Path -LiteralPath (Join-Path $assets 'indexes') -PathType Container) -and (Test-Path -LiteralPath (Join-Path $assets 'objects') -PathType Container)
if(-not $hasAssets){Write-Warning 'O JAR contém metadados, mas a pasta assets/indexes e assets/objects não foi encontrada ao lado de versions. Os discos podem ficar sem áudio.'}
if($CheckOnly){Write-Output 'JAVA_LOCAL_CONFIG_CHECK_OK';return}
$pin=Join-Path $package 'java-local.json'
if(Test-Path -LiteralPath $pin){$null=Geral-Real $pin $false}
$tmp=Join-Path $package 'java-local.tmp.json'
if(Test-Path -LiteralPath $tmp){throw 'Arquivo temporário já existe; nenhuma configuração foi alterada.'}
$record=[ordered]@{path=$java;sha256=(Geral-FileHash -LiteralPath $java -Algorithm SHA256).Hash.ToLowerInvariant()}
try{
    [IO.File]::WriteAllText($tmp,($record|ConvertTo-Json -Compress),[Text.UTF8Encoding]::new($false))
    Move-Item -LiteralPath $tmp -Destination $pin -Force
}finally{if(Test-Path -LiteralPath $tmp -PathType Leaf){Remove-Item -LiteralPath $tmp}}
if((Validated-G39Pin $pin) -ine $java){throw 'Não foi possível validar a configuração Java.'}
Write-Output 'JAVA_LOCAL_CONFIG_OK instalacao configurada somente nesta previa; abra os testes novamente.'
