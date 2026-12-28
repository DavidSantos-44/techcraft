param([string]$ArteLocal="")
$ErrorActionPreference='Stop'
$folder=$PSScriptRoot
$root=(Resolve-Path -LiteralPath (Join-Path $folder 'qa-end-nativo')).Path
$exe=(Resolve-Path -LiteralPath (Join-Path $folder 'techcraft-morcego-t.exe')).Path
Add-Type -AssemblyName System.IO.Compression.FileSystem
function Has-Sheets([string]$p){
    if(!$p -or !(Test-Path -LiteralPath $p -PathType Leaf)){return $false}
    try {
        $z=[IO.Compression.ZipFile]::OpenRead($p)
        try {return $null -ne $z.GetEntry('assets/minecraft/textures/entity/bat.png') -and $null -ne $z.GetEntry('assets/minecraft/textures/entity/endermite.png')}
        finally {$z.Dispose()}
    }catch{return $false}
}
if($ArteLocal -and !(Has-Sheets $ArteLocal)){throw 'Arquivo local sem as duas folhas nativas exigidas.'}
if(!$ArteLocal){
    $c=@($env:TECHCRAFT_JAVA_REF,(Join-Path (Split-Path -Parent $folder) 'textures.zip'))
    if($env:MINECRAFT_HOME){$c+=(Join-Path $env:MINECRAFT_HOME 'versions\1.21.1\1.21.1.jar')}
    if($env:APPDATA){$c+=(Join-Path $env:APPDATA '.minecraft\versions\1.21.1\1.21.1.jar')}
    if($env:USERPROFILE){$c+=(Join-Path $env:USERPROFILE 'curseforge\minecraft\Install\versions\1.21.1\1.21.1.jar')}
    $ArteLocal=$c|Where-Object {Has-Sheets $_}|Select-Object -First 1
}
if(!$ArteLocal){
    Add-Type -AssemblyName System.Windows.Forms
    $dialog=New-Object System.Windows.Forms.OpenFileDialog
    $dialog.Title='Selecione seu JAR/ZIP local do Minecraft original (com morcego e endermite)'
    $dialog.Filter='JAR ou ZIP local (*.jar;*.zip)|*.jar;*.zip'
    try{if($dialog.ShowDialog() -ne [System.Windows.Forms.DialogResult]::OK){exit 1};$ArteLocal=$dialog.FileName}
    finally{$dialog.Dispose()}
}
if(!(Has-Sheets $ArteLocal)){throw 'Folhas locais exigidas ausentes; o teste nao foi iniciado.'}
$ArteLocal=(Resolve-Path -LiteralPath $ArteLocal).Path
# Local read only. No download, copy or extraction into the distributed package.
Get-ChildItem Env:|Where-Object Name -like 'TECHCRAFT_*'|ForEach-Object{Remove-Item "Env:$($_.Name)"}
$env:TECHCRAFT_UPDATE_URL='off'
$env:TECHCRAFT_GERAL_LAUNCH_MODE='T'
$env:TECHCRAFT_GERAL_LAUNCH_ROOT=$root
$env:TECHCRAFT_QA_END_NATIVO_ROOT=$root
$env:TECHCRAFT_QA_PHANTOM_ROOT=$root
$env:TECHCRAFT_QA_PHANTOM_TIMING='1'
$env:TECHCRAFT_QA_PHANTOM_NATURAL='1'
$env:TECHCRAFT_QA_ICONES='1'
$env:TECHCRAFT_JAVA_REF=$ArteLocal
$env:JOGO_SEM_PAUSA='1'
Push-Location $root
try { & $exe;exit $LASTEXITCODE } finally{Pop-Location}
