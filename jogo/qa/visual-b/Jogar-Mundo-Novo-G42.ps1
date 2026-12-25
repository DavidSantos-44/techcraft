# Optional isolated N new worlds with local End ship catalogue; no asset copying.
param([switch]$CheckOnly,[switch]$ProvarProcesso)
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot 'Liga-Raiz-Geral.ps1')
Clear-GeralLaunchRoot
. (Join-Path $PSScriptRoot 'Resolve-Java-Geral39.ps1')
$package=Geral-Real $PSScriptRoot $true
$exe=Geral-Real (Join-Path $package 'TechCraft.exe') $false
$m=Geral-Manifest $package $exe 'N'
if($m.tipo -cnotin @('previa-geral-41','previa-geral-42','previa-geral-43','previa-geral-44')){throw 'Identidade N de mundo novo não declarada.'}
if($ProvarProcesso){Assert-GeralProcessProof $package}
# Explicit local reference is authoritative, even if the catalogue is absent.
$explicit=$env:TECHCRAFT_JAVA_REF
Get-ChildItem Env:|Where-Object {$_.Name -like 'TECHCRAFT_QA_*'}|ForEach-Object {Remove-Item -LiteralPath ('Env:'+$_.Name)}
foreach($key in @('TECHCRAFT_NASCENTES_NOVO_MUNDO','TECHCRAFT_NASCENTES_RUNTIME_SESSION','TECHCRAFT_MALHA_PARCIAL','TECHCRAFT_ENTITY_FACE_ARRAY','TECHCRAFT_PERF_HUD_EXATO','TECHCRAFT_PERF_VISIBLE_QUEUE','TECHCRAFT_PERF_FRUSTUM_MASK')){Remove-Item -LiteralPath ('Env:'+$key) -ErrorAction SilentlyContinue}
$env:TECHCRAFT_UPDATE_URL='off';$env:TECHCRAFT_END_NAVIO_NOVOS_MUNDOS='1';$env:TECHCRAFT_END_NAVIO_EXIGIR='1';$env:JOGO_SEM_PAUSA='1'
function Test-NLocalCatalog([string]$candidate){
    $jar=Compatible-G39Jar $candidate
    if(-not $jar){return}
    $env:TECHCRAFT_JAVA_REF=$jar
    Push-Location -LiteralPath $package
    $oldPreference=$ErrorActionPreference
    try{$ErrorActionPreference='Continue';$rows=@(& $exe '--techcraft-end-catalog-check' $jar 2>&1|ForEach-Object {$_.ToString()});$status=$LASTEXITCODE}finally{$ErrorActionPreference=$oldPreference;Pop-Location}
    if($status -eq 0 -and $rows -ccontains 'END_LOCAL_CATALOG_OK pieces=20 rotations=4'){return $jar}
}
$java=$null
if($explicit){
    $java=Test-NLocalCatalog $explicit
    if(-not $java){throw 'O JAR indicado não contém catálogo End completo. Não foi substituído por outra instalação; nenhum mundo foi criado.'}
}else{
    $candidates=@()
    $pin=Validated-G39Pin (Join-Path $package 'java-local.json');if($pin){$candidates+=$pin}
    $places=@((Split-Path -Parent $package));if($env:USERPROFILE){$places+=(Join-Path $env:USERPROFILE 'Downloads')}
    foreach($place in ($places|Select-Object -Unique)){
        if(-not(Test-Path -LiteralPath $place -PathType Container)){continue}
        foreach($folder in (Get-ChildItem -LiteralPath $place -Directory -Filter 'techcraft-bancada-texturas-ab-java-local-02ac257*' -ErrorAction SilentlyContinue)){
            $pin=Validated-G39Pin (Join-Path $folder.FullName 'Resultados/referencia-java.json');if($pin){$candidates+=$pin}
        }
    }
    $roots=@($env:MINECRAFT_HOME);if($env:APPDATA){$roots+=(Join-Path $env:APPDATA '.minecraft')}
    foreach($ver in @('1.21.1','1.21.8')){foreach($rootCandidate in ($roots|Select-Object -Unique)){if($rootCandidate){$candidates+=(Join-Path $rootCandidate ('versions/'+$ver+'/'+$ver+'.jar'))}}}
    foreach($candidate in ($candidates|Select-Object -Unique)){$java=Test-NLocalCatalog $candidate;if($java){break}}
    if(-not $java -and -not $CheckOnly){
        Add-Type -AssemblyName System.Windows.Forms
        $dialog=New-Object Windows.Forms.OpenFileDialog
        try{$dialog.Title='Escolha o JAR Java local com catálogo de cidades do End';$dialog.Filter='Minecraft Java (*.jar)|*.jar';if($dialog.ShowDialog() -eq [Windows.Forms.DialogResult]::OK){$java=Test-NLocalCatalog $dialog.FileName}}finally{$dialog.Dispose()}
    }
    if(-not $java){throw 'Catálogo End local não encontrado. Nenhum mundo foi criado; Jogar-Geral continua disponível.'}
}
$env:TECHCRAFT_JAVA_REF=$java
Write-Output 'END_LOCAL_CATALOG_OK pieces=20 rotations=4'
Write-Output ('END_LOCAL_CATALOG_SOURCE file='+[IO.Path]::GetFileName($java))
$root=Join-Path $package 'mundo-livre';$worlds=Join-Path $root 'mundos';$updater=Join-Path $root 'atualizador.txt'
foreach($dir in @($root,$worlds)){if(Test-Path -LiteralPath $dir){$null=Geral-Real $dir $true}}
if(Test-Path -LiteralPath $updater){$null=Geral-Real $updater $false;if((Get-Content -LiteralPath $updater -Raw).Trim() -cne 'off'){throw 'Atualizador N precisa ficar desligado.'}}
if($CheckOnly){Write-Output 'G42_END_N_PREFLIGHT_OK writes=0';exit 0}
# Only create isolated preview folder after the validated catalogue proof.
if(-not (Test-Path -LiteralPath $root)){New-Item -ItemType Directory -Path $root|Out-Null}
$root=Geral-Real $root $true
if(-not (Test-Path -LiteralPath $worlds)){New-Item -ItemType Directory -Path $worlds|Out-Null}
if(-not (Test-Path -LiteralPath $updater)){[IO.File]::WriteAllText($updater,'off',[Text.Encoding]::ASCII)}
$texture=Join-Path $package 'textures.zip';if(Test-Path -LiteralPath $texture -PathType Leaf){$env:TEXTURAS_MINECRAFT=Geral-Real $texture $false}
if($ProvarProcesso){Invoke-GeralProcessProof $package $exe $root 'N';exit 0}
$game=Start-GeralGame $package $exe $root 'N'
exit $game.ExitCode
