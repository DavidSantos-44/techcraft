# Optional signed test modes only. Never downloads/copies Java assets.
Add-Type -AssemblyName System.IO.Compression.FileSystem
function Compatible-G39Jar([string]$candidate){
    if(-not $candidate -or -not (Test-Path -LiteralPath $candidate -PathType Leaf)){return}
    try{
        $jar=Geral-Real $candidate $false
        if([IO.Path]::GetExtension($jar) -ine '.jar'){return}
        $zip=[IO.Compression.ZipFile]::OpenRead($jar)
        try{
            foreach($name in @('stone','dirt','grass_block_top','grass_block_side','sand','gravel','oak_log','oak_leaves','water_still')){
                if($null -eq $zip.GetEntry("assets/minecraft/textures/block/$name.png")){return}
            }
            return $jar
        }finally{$zip.Dispose()}
    }catch{return}
}
function Validated-G39Pin([string]$pin){
    if(-not(Test-Path -LiteralPath $pin -PathType Leaf)){return}
    try{
        $pin=Geral-Real $pin $false
        if((Get-Item -LiteralPath $pin).Length -gt 16384){return}
        $ref=Get-Content -LiteralPath $pin -Raw|ConvertFrom-Json
        if($ref.sha256 -notmatch '^[a-fA-F0-9]{64}$' -or -not [IO.Path]::IsPathRooted([string]$ref.path)){return}
        $jar=Compatible-G39Jar $ref.path
        if($jar -and (Geral-FileHash -LiteralPath $jar -Algorithm SHA256).Hash -ieq $ref.sha256){return $jar}
    }catch{return}
}
function Resolve-Geral39Java([string]$package,[switch]$CheckOnly){
    $java=Compatible-G39Jar $env:TECHCRAFT_JAVA_REF
    if($java){return $java}
    $java=Validated-G39Pin (Join-Path $package 'java-local.json')
    if($java){return $java}
    $places=@((Split-Path -Parent $package))
    if($env:USERPROFILE){$places+=Join-Path $env:USERPROFILE 'Downloads'}
    foreach($place in ($places | Select-Object -Unique)){
        if(-not(Test-Path -LiteralPath $place -PathType Container)){continue}
        foreach($folder in (Get-ChildItem -LiteralPath $place -Directory -Filter 'techcraft-bancada-texturas-ab-java-local-02ac257*' -ErrorAction SilentlyContinue)){
            $java=Validated-G39Pin (Join-Path $folder.FullName 'Resultados/referencia-java.json')
            if($java){return $java}
        }
    }
    $roots=@($env:MINECRAFT_HOME)
    if($env:APPDATA){$roots+=(Join-Path $env:APPDATA '.minecraft')}
    foreach($version in @('1.21.1','1.21.8')){
        foreach($root in ($roots|Select-Object -Unique)){
            if($root){
                $java=Compatible-G39Jar (Join-Path $root ('versions/'+$version+'/'+$version+'.jar'))
                if($java){return $java}
            }
        }
    }
    if($CheckOnly){return}
    # Only when the person explicitly opens optional QA and discovery fails.
    Add-Type -AssemblyName System.Windows.Forms
    $d=New-Object Windows.Forms.OpenFileDialog
    try{
        $d.Title='Selecione o JAR da sua instalação Minecraft Java'
        $d.Filter='Minecraft Java (*.jar)|*.jar'
        if($d.ShowDialog() -eq [Windows.Forms.DialogResult]::OK){
            return (Compatible-G39Jar $d.FileName)
        }
    }finally{$d.Dispose()}
}
