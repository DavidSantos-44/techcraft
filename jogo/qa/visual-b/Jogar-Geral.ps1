param([switch]$CheckOnly, [switch]$PrepararSemAbrir, [switch]$MundoNovo, [switch]$NascentesPiloto, [switch]$MalhaAB, [switch]$ProvarProcesso)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'Liga-Raiz-Geral.ps1')
Clear-GeralLaunchRoot
Add-Type -AssemblyName System.IO.Compression.FileSystem

# Capability is optional. A complete stage can be inspected before
# manifesto assembly, but only a real manifest can set runtime flags.
function Test-LavaStage([string]$qa,[string]$worlds,$manifest,[bool]$preparing) {
    $scene=Join-Path $worlds 'qa-lava-nether-v113'
    $rootMarker=Join-Path $qa 'qa-lava-v113-root.txt'
    $worldMarker=Join-Path $scene 'qa-lava-v113-world.txt'
    $property=if($manifest){$manifest.PSObject.Properties['lava_qa']}else{$null}
    if($property -and $property.Value -isnot [bool]){throw 'Capability V113 inválida.'}
    $cap=[bool]($property -and $property.Value)
    if($cap){
        if($manifest.tipo -cmatch '^previa-geral-([0-9]+)$'){$version=[int]$Matches[1]}else{throw 'Capability V113 exige Geral26+.'}
        if($version -lt 26){throw 'Capability V113 exige Geral26+.'}
    }
    $present=(Test-Path -LiteralPath $scene) -or (Test-Path -LiteralPath $rootMarker)
    if(-not $cap -and -not $present){return 0}
    if(-not $cap -and -not $preparing){throw 'Cena V113 não consta no manifesto.'}
    $null=Geral-Real $scene $true
    foreach($p in @($rootMarker,$worldMarker,(Join-Path $scene 'meta.cfg'),(Join-Path $scene 'mundo.dvxl'))){$null=Geral-Real $p $false}
    if([Convert]::ToBase64String([IO.File]::ReadAllBytes($rootMarker)) -cne [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes("TECHCRAFT QA LAVA V113 ROOT 1`n")) -or
       [Convert]::ToBase64String([IO.File]::ReadAllBytes($worldMarker)) -cne [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes("TECHCRAFT QA LAVA V113 WORLD 1`n"))){throw 'Marcador V113 inválido.'}
    $file=[IO.File]::OpenRead((Join-Path $scene 'mundo.dvxl'))
    try{$head=New-Object byte[] 8;if($file.Read($head,0,8) -ne 8 -or [Text.Encoding]::ASCII.GetString($head,0,4) -cne 'DVXL' -or [BitConverter]::ToUInt32($head,4) -ne 113){throw 'Save V113 inválido.'}}finally{$file.Dispose()}
    if($cap){return 2}else{return 1}
}

function Set-LavaStageFlags([int]$mode,[string]$qa) {
    if($mode -eq 2){
        $env:TECHCRAFT_QA_LAVA_V113='1'
        $env:TECHCRAFT_QA_LAVA_V113_ROOT=$qa
    }else{
        Remove-Item Env:TECHCRAFT_QA_LAVA_V113 -ErrorAction SilentlyContinue
        Remove-Item Env:TECHCRAFT_QA_LAVA_V113_ROOT -ErrorAction SilentlyContinue
    }
}

function Compatible([string]$Path) {
    if (-not $Path -or [IO.Path]::GetExtension($Path) -ine '.jar' -or
        -not (Test-Path -LiteralPath $Path -PathType Leaf)) { return }
    try {
        $archive = [IO.Compression.ZipFile]::OpenRead($Path)
        try {
            foreach ($name in @('stone','dirt','grass_block_top','grass_block_side',
                                 'sand','gravel','oak_log','oak_leaves','water_still')) {
                if ($null -eq $archive.GetEntry("assets/minecraft/textures/block/$name.png")) { return }
            }
            return (Get-Item -LiteralPath $Path).FullName
        } finally { $archive.Dispose() }
    } catch [IO.InvalidDataException] { return } catch [IO.IOException] { return }
}

function From-Pin([string]$Pin) {
    if (-not (Test-Path -LiteralPath $Pin -PathType Leaf)) { return }
    try {
        $data = Get-Content -LiteralPath $Pin -Raw | ConvertFrom-Json
        $jar = Compatible $data.path
        if ($jar -and (Get-FileHash -LiteralPath $jar).Hash -ieq $data.sha256) { return $jar }
    } catch { return }
}

function Resolve-Java {
    $pin = Join-Path $PSScriptRoot 'java-local.json'
    $jar = From-Pin $pin
    if ($jar) { return $jar }
    # Reuse only the reference from the corrected A/B package, if its
    # extracted directory is beside this package or directly in Downloads.
    $places = @((Split-Path -Parent $PSScriptRoot))
    if ($env:USERPROFILE) { $places += (Join-Path $env:USERPROFILE 'Downloads') }
    foreach ($place in ($places | Select-Object -Unique)) {
        if (-not $place -or -not (Test-Path -LiteralPath $place -PathType Container)) { continue }
        $folders = Get-ChildItem -LiteralPath $place -Directory -Filter 'techcraft-bancada-texturas-ab-java-local-02ac257*' -ErrorAction SilentlyContinue
        foreach ($folder in $folders) {
            $oldPin = Join-Path $folder.FullName 'Resultados/referencia-java.json'
            $jar = From-Pin $oldPin
            if ($jar) { break }
        }
        if ($jar) { break }
    }
    if (-not $jar -and -not $CheckOnly) {
        $roots = @($env:MINECRAFT_HOME)
        if ($env:APPDATA) { $roots += (Join-Path $env:APPDATA '.minecraft') }
        foreach ($root in $roots) {
            if (-not $root) { continue }
            $versions = Join-Path $root 'versions'
            if (-not (Test-Path -LiteralPath $versions -PathType Container)) { continue }
            $files = Get-ChildItem -LiteralPath $versions -Directory |
                ForEach-Object { Join-Path $_.FullName ($_.Name + '.jar') } |
                Where-Object { Test-Path -LiteralPath $_ -PathType Leaf } |
                ForEach-Object { Get-Item -LiteralPath $_ } | Sort-Object -Property @{Expression={$_.Name -eq '1.21.1.jar'};Descending=$true},@{Expression='LastWriteTimeUtc';Descending=$true}
            foreach ($file in $files) {
                $jar = Compatible $file.FullName
                if ($jar) { break }
            }
            if ($jar) { break }
        }
    }
    if (-not $jar -and -not $CheckOnly) {
        Add-Type -AssemblyName System.Windows.Forms
        $dialog = New-Object Windows.Forms.OpenFileDialog
        try {
            $dialog.Title = 'TechCraft: selecione o JAR do seu Minecraft Java'
            $dialog.Filter = 'Minecraft Java (*.jar)|*.jar'
            if ($dialog.ShowDialog() -eq [Windows.Forms.DialogResult]::OK) {
                $jar = Compatible $dialog.FileName
                if (-not $jar) { throw 'Esse JAR nao tem as texturas do cliente Minecraft Java.' }
            }
        } finally { $dialog.Dispose() }
    }
    return $jar
}


# A travessia depende do caminho encontrado com o catálogo local.
# Ela é opcional: uma incompatibilidade não fecha a prévia inteira.
function Try-Prepare-Trail([string]$Tool, [string]$Java, [string]$QaRoot) {
    if (-not (Test-Path -LiteralPath $Tool -PathType Leaf)) { return }
    try {
        $output = @(& $Tool $Java $QaRoot 2>$null)
        $status = $LASTEXITCODE
        if ($status -eq 0 -and ($output -cmatch '^END_TRAIL_QA_READY seed=6 fresh=(true|false)$')) {
            $output | Write-Output
            return
        }
    } catch {
        # Windows PowerShell também pode transformar stderr nativo em erro.
    }
    Write-Warning 'Travessia a pe indisponivel nesta rodada; os outros mundos permanecem acessiveis.'
    Write-Output 'END_TRAIL_QA_DEFERRED'
}

function Try-Prepare-Ship([string]$Tool, [string]$Java, [string]$QaRoot) {
    if (Test-Path -LiteralPath $Tool -PathType Leaf) {
        try {
            $output = @(& $Tool $Java $QaRoot 2>$null)
            $status = $LASTEXITCODE
            if ($status -eq 0 -and ($output -cmatch '^END_GENERAL_READY seed=[0-9]+$')) {
                $output | Write-Output
                return
            }
        } catch {
            # A recusa do preparador nao invalida os mundos que ja vieram no ZIP.
        }
    }
    Write-Warning 'Navio do End indisponivel nesta rodada; os outros mundos permanecem acessiveis.'
    Write-Output 'END_SHIP_QA_DEFERRED'
}

try {
    if($ProvarProcesso){Assert-GeralProcessProof $PSScriptRoot; if($CheckOnly -or $PrepararSemAbrir){throw "Prova exige caminho real."}}
    Get-ChildItem Env:|Where-Object {$_.Name -like 'TECHCRAFT_QA_*'}|ForEach-Object {Remove-Item -LiteralPath ("Env:" + $_.Name)}
    $malhaFlags=@('TECHCRAFT_MALHA_PARCIAL','TECHCRAFT_ENTITY_FACE_ARRAY','TECHCRAFT_PERF_HUD_EXATO','TECHCRAFT_PERF_VISIBLE_QUEUE','TECHCRAFT_PERF_FRUSTUM_MASK','TECHCRAFT_QA_MALHA_AB_ROOT','TECHCRAFT_QA_MALHA_AB_MODE')
    foreach ($flag in $malhaFlags) { Remove-Item -LiteralPath ("Env:" + $flag) -ErrorAction SilentlyContinue }
    if (-not $MalhaAB) {
        if (@($malhaFlags | Where-Object {Test-Path -LiteralPath ("Env:" + $_)}).Count -ne 0) { throw 'Malha parcial herdada fora da bancada.' }
        if ($PrepararSemAbrir) { Write-Output 'GENERAL_MESH_OPTIN_CLEAN_OK' }
    }
    $qa = Join-Path $PSScriptRoot 'qa-end-nativo'
    $worlds = Join-Path $qa 'mundos'
    $exe = Join-Path $PSScriptRoot 'TechCraft-Visual-B.exe'
    $ship = Join-Path $PSScriptRoot 'Preparar-Navio.exe'
    $trail = Join-Path $PSScriptRoot 'Preparar-Travessia.exe'
    $phantom = Join-Path $PSScriptRoot 'dot_qa_phantom.exe'
    $updater = Join-Path $qa 'atualizador.txt'
    foreach ($path in @($exe,$phantom,$updater)) {
        if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { throw 'Extraia o ZIP inteiro antes de abrir a previa.' }
    }
    foreach ($path in @($qa,$worlds,(Join-Path $worlds 'qa-texturas-no-mundo'),(Join-Path $worlds 'qa-texturas-no-criativo'),(Join-Path $worlds 'qa-phantom-relogio'),(Join-Path $worlds 'qa-arvores-na-neve'),(Join-Path $worlds 'qa-nascente-subterranea'))) {
        $item = Get-Item -LiteralPath $path -Force
        if (-not $item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
            throw 'Os mundos da previa precisam estar em pastas reais e separadas dos seus saves.'
        }
    }
    $pair = Join-Path $worlds 'qa-duas-nascentes'
    $pairItem = Get-Item -LiteralPath $pair -Force -ErrorAction SilentlyContinue
    if ($pairItem) {
        if (-not $pairItem.PSIsContainer -or ($pairItem.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
            throw 'A pasta das duas nascentes precisa estar dentro da previa, sem atalhos.'
        }
        foreach ($file in @('meta.cfg','mundo.dvxl')) {
            $save = Get-Item -LiteralPath (Join-Path $pair $file) -Force
            if ($save.PSIsContainer -or ($save.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
                throw 'Arquivos das duas nascentes precisam estar dentro da previa, sem atalhos.'
            }
        }
    }
    $cat = Get-Item -LiteralPath (Join-Path $worlds 'qa-gato') -Force -ErrorAction SilentlyContinue
    if ($cat) {
        if (-not $cat.PSIsContainer -or ($cat.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
            throw 'A arena do gato precisa estar dentro da previa, sem atalhos.'
        }
        foreach ($file in @('meta.cfg','mundo.dvxl')) {
            $save = Get-Item -LiteralPath (Join-Path $cat.FullName $file) -Force
            if ($save.PSIsContainer -or ($save.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
                throw 'Arquivos da arena do gato precisam estar dentro da previa, sem atalhos.'
            }
        }
    }
    $cave = Get-Item -LiteralPath (Join-Path $worlds 'qa-caverna-profunda') -Force -ErrorAction SilentlyContinue
    if ($cave) {
        if (-not $cave.PSIsContainer -or ($cave.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
            throw 'A caverna profunda precisa estar dentro da previa, sem atalhos.'
        }
        foreach ($file in @('meta.cfg','mundo.dvxl')) {
            $save = Get-Item -LiteralPath (Join-Path $cave.FullName $file) -Force
            if ($save.PSIsContainer -or ($save.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
                throw 'Arquivos da caverna profunda precisam estar dentro da previa, sem atalhos.'
            }
        }
    }
    if ((Get-Content -LiteralPath $updater -Raw).Trim() -cne 'off') { throw 'Atualizador da previa precisa estar desligado.' }
    $java = if ($env:TECHCRAFT_JAVA_REF) { Compatible $env:TECHCRAFT_JAVA_REF } else { Resolve-Java }
    if (-not $java -and $env:TECHCRAFT_JAVA_REF -and -not $CheckOnly) { $java = Resolve-Java }
    if (-not $java) { throw 'Nenhum JAR local de Minecraft Java foi encontrado.' }
    if (@(@($MundoNovo,$NascentesPiloto,$MalhaAB) | Where-Object {$_}).Count -gt 1) { throw "Escolha um modo de mundo por vez." }
    if ($MalhaAB) {
        $helper=Join-Path $PSScriptRoot 'Jogar-Malha-AB.ps1'
        $prep=Join-Path $PSScriptRoot 'Preparar-Malha-AB.exe'
        foreach ($file in @($helper,$prep,$exe)) {
            $item=Get-Item -LiteralPath $file -Force
            if ($item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
                throw 'A bancada M exige arquivos reais deste pacote.'
            }
        }
        if ($CheckOnly) { Write-Output 'GENERAL_MESH_AB_PREFLIGHT_OK'; exit 0 }
        if (-not $PrepararSemAbrir) {
            $manifest=Geral-Manifest $PSScriptRoot $exe
            Assert-GeralHelper $PSScriptRoot $helper 'malha_helper_sha256' $manifest
            Assert-GeralHelper $PSScriptRoot $prep 'malha_preparador_sha256' $manifest
        }
        if ($PrepararSemAbrir) {
            & powershell.exe -NoProfile -ExecutionPolicy Bypass -File $helper -GameExe $exe -SceneExe $prep -JavaJar $java -PrepararSemAbrir
        } elseif($ProvarProcesso){
            & powershell.exe -NoProfile -ExecutionPolicy Bypass -File $helper -GameExe $exe -SceneExe $prep -JavaJar $java -ProvarProcesso
        } else {
            & powershell.exe -NoProfile -ExecutionPolicy Bypass -File $helper -GameExe $exe -SceneExe $prep -JavaJar $java
        }
        exit $LASTEXITCODE
    }
    if ($MundoNovo -or $NascentesPiloto) {
        # A mesma cópia do jogo, mas outro diretório. Nenhuma bancada
        # ou atalho F7, e nenhum arquivo dentro dos mundos pessoais.
        $normal = Join-Path $PSScriptRoot $(if ($NascentesPiloto) { 'mundo-nascentes-piloto' } else { 'mundo-livre' })
        $normalWorlds = Join-Path $normal 'mundos'
        $normalUpdater = Join-Path $normal 'atualizador.txt'
        foreach ($directory in @($normal,$normalWorlds)) {
            $existing = Get-Item -LiteralPath $directory -Force -ErrorAction SilentlyContinue
            if ($existing -and (-not $existing.PSIsContainer -or ($existing.Attributes -band [IO.FileAttributes]::ReparsePoint))) {
                throw 'O modo mundo novo precisa de pastas reais dentro da previa.'
            }
        }
        $existing = Get-Item -LiteralPath $normalUpdater -Force -ErrorAction SilentlyContinue
        if ($existing -and ($existing.PSIsContainer -or ($existing.Attributes -band [IO.FileAttributes]::ReparsePoint) -or
            (Get-Content -LiteralPath $normalUpdater -Raw).Trim() -cne 'off')) {
            throw 'Atualizador do mundo livre precisa estar desligado.'
        }
        if (Test-Path -LiteralPath $normalWorlds -PathType Container) {
            foreach ($world in (Get-ChildItem -LiteralPath $normalWorlds -Force)) {
                if ($world.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw 'Mundo livre nao aceita atalhos.' }
                if ($world.PSIsContainer) {
                    foreach ($file in (Get-ChildItem -LiteralPath $world.FullName -Force)) {
                        if ($file.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw 'Save do mundo livre nao aceita atalhos.' }
                    }
                }
            }
        }
        if ($CheckOnly) {
            if ($NascentesPiloto) { Write-Output 'GENERAL_SPRING_PILOT_PREFLIGHT_OK' } else { Write-Output 'GENERAL_NEW_WORLD_PREFLIGHT_OK' }; exit 0
        }
        if (-not (Test-Path -LiteralPath $normalWorlds -PathType Container)) {
            New-Item -ItemType Directory -Path $normalWorlds -Force | Out-Null
        }
        if (-not (Test-Path -LiteralPath $normalUpdater -PathType Leaf)) {
            'off' | Set-Content -Encoding ascii -LiteralPath $normalUpdater
        }
        Get-ChildItem Env: | Where-Object { $_.Name -like 'TECHCRAFT_QA_*' } |
            ForEach-Object { Remove-Item -LiteralPath ("Env:" + $_.Name) }
        $env:TEXTURAS_MINECRAFT = $null
        $env:TECHCRAFT_JAVA_REF = $java
        $env:TECHCRAFT_END_NAVIO_NOVOS_MUNDOS = if ($NascentesPiloto) { $null } else { '1' }
        $env:TECHCRAFT_END_NAVIO_EXIGIR = if ($NascentesPiloto) { $null } else { '1' }
        $env:TECHCRAFT_NASCENTES_NOVO_MUNDO = if ($NascentesPiloto) { '1' } else { $null }
        $env:TECHCRAFT_UPDATE_URL = 'off'
        if ($PrepararSemAbrir) {
            if (@(Get-ChildItem Env: | Where-Object { $_.Name -like 'TECHCRAFT_QA_*' }).Count -ne 0 -or
                $env:TECHCRAFT_UPDATE_URL -cne 'off') { throw 'Ambiente do mundo novo incorreto.' }
            if ($NascentesPiloto) {
                if ($env:TECHCRAFT_NASCENTES_NOVO_MUNDO -cne '1' -or $env:TECHCRAFT_END_NAVIO_NOVOS_MUNDOS -or $env:TECHCRAFT_END_NAVIO_EXIGIR) { throw 'Piloto de nascentes nao isolado.' }
                Write-Output 'GENERAL_SPRING_PILOT_MODE_OK qa=0 pilot=1 native=0 updater=off'
            } else {
                if ($env:TECHCRAFT_END_NAVIO_NOVOS_MUNDOS -cne '1' -or $env:TECHCRAFT_END_NAVIO_EXIGIR -cne '1' -or $env:TECHCRAFT_NASCENTES_NOVO_MUNDO) { throw 'Modo livre nao isolado.' }
                Write-Output 'GENERAL_NEW_WORLD_MODE_OK qa=0 native=1 strict=1 updater=off'
            }
            exit 0
        }
        if($ProvarProcesso){Invoke-GeralProcessProof $PSScriptRoot $exe $normal $(if($NascentesPiloto){'S'}else{'N'});exit 0}
        $game = Start-GeralGame $PSScriptRoot $exe $normal $(if($NascentesPiloto){'S'}else{'N'})
        exit $game.ExitCode
    }
    $lavaMode=0
    if(-not $CheckOnly -and -not $PrepararSemAbrir){
        # Autenticar antes de qualquer auxiliar que possa preparar save.
        $manifest=Geral-Manifest $PSScriptRoot $exe
        $lavaMode=Test-LavaStage $qa $worlds $manifest $false
        Assert-GeralHelper $PSScriptRoot $phantom 'phantom_sha256' $manifest
        if(Test-Path -LiteralPath $ship -PathType Leaf){Assert-GeralHelper $PSScriptRoot $ship 'navio_preparador_sha256' $manifest}
        if(Test-Path -LiteralPath $trail -PathType Leaf){Assert-GeralHelper $PSScriptRoot $trail 'travessia_preparador_sha256' $manifest}
        Set-GeralLaunchRoot $PSScriptRoot $exe $qa 'T'
    }elseif($PrepararSemAbrir){$lavaMode=Test-LavaStage $qa $worlds $null $true}
    & $phantom '--check-natural' $java $qa
    if ($LASTEXITCODE -ne 0) { throw 'A bancada do phantom nao reconheceu a textura da sua instalacao Java.' }
    if ($CheckOnly) { Write-Output 'GENERAL_PREFLIGHT_OK'; exit 0 }

    $shipResult = @(Try-Prepare-Ship $ship $java $qa)
    $shipResult | Write-Output
    $shipDeferred = $shipResult -ccontains 'END_SHIP_QA_DEFERRED'
    $env:TECHCRAFT_QA_END_SHIP_DEFERRED_ROOT = if ($shipDeferred) { $qa } else { $null }
    $trailResult = @(Try-Prepare-Trail $trail $java $qa)
    $trailResult | Write-Output
    # Vale só para a pasta que o preparador acabou de conferir, no
    # processo filho. A próxima abertura limpa a negativa anterior.
    $deferred = $trailResult -ccontains 'END_TRAIL_QA_DEFERRED'
    $env:TECHCRAFT_QA_END_TRAIL_DEFERRED_ROOT = if ($deferred) { $qa } else { $null }
    # Só T autoriza a cena de caixa shulker, com caminho canônico no App.
    $shulkerRoot = $null
    $shulkerScene = Join-Path $worlds 'qa-caixa-shulker'
    if (Test-Path -LiteralPath $shulkerScene) {
        $dir = Get-Item -LiteralPath $shulkerScene -Force
        if (-not $dir.PSIsContainer -or ($dir.Attributes -band [IO.FileAttributes]::ReparsePoint)) { throw 'Cena de caixa shulker fora da raiz QA.' }
        foreach ($name in @('mundo.dvxl','meta.cfg')) {
            $file = Get-Item -LiteralPath (Join-Path $shulkerScene $name) -Force
            if ($file.PSIsContainer -or ($file.Attributes -band [IO.FileAttributes]::ReparsePoint)) { throw 'Arquivo da caixa shulker inválido.' }
        }
        $shulkerRoot = $qa
    }
    $env:TECHCRAFT_QA_SHULKER_ROOT = $shulkerRoot
    if ($shulkerRoot -and $env:TECHCRAFT_QA_SHULKER_ROOT -cne $qa) { throw 'Raiz shulker não vinculada à sessão T.' }
    # V111 only in T and only with both fixture and dedicated marker.
    $rsbMarker=Join-Path $qa 'qa-redstone-block-root.txt'
    $rsbWorld=Join-Path $worlds 'qa-bloco-redstone'
    if ((Test-Path -LiteralPath $rsbMarker) -or (Test-Path -LiteralPath $rsbWorld)) {
        $scene=Get-Item -LiteralPath $rsbWorld -Force
        if(-not $scene.PSIsContainer -or ($scene.Attributes -band [IO.FileAttributes]::ReparsePoint)){throw 'Cena bloco redstone inválida.'}
        foreach($path in @($rsbMarker,(Join-Path $rsbWorld 'meta.cfg'),(Join-Path $rsbWorld 'mundo.dvxl'))){
            $file=Get-Item -LiteralPath $path -Force
            if($file.PSIsContainer -or ($file.Attributes -band [IO.FileAttributes]::ReparsePoint)){throw 'Arquivo bloco redstone inválido.'}
        }
        if((Get-Content -LiteralPath $rsbMarker -Raw).Trim() -cne 'TECHCRAFT QA REDSTONE BLOCK ROOT 1'){throw 'Marcador bloco redstone inválido.'}
        $env:TECHCRAFT_QA_REDSTONE_BLOCK='1'
        $env:TECHCRAFT_QA_REDSTONE_BLOCK_ROOT=$qa
    }
    Set-LavaStageFlags $lavaMode $qa
    if ($PrepararSemAbrir) {
        Write-Output ("GENERAL_LAVA_ROOT_MODE candidate="+[int]($lavaMode -eq 1)+" enabled="+[int]($lavaMode -eq 2))
        $packageMode = [int]$deferred
        Write-Output ("GENERAL_REDSTONE_ROOT_MODE enabled="+[int]($env:TECHCRAFT_QA_REDSTONE_BLOCK_ROOT -ceq $qa))
        Write-Output "GENERAL_TRAIL_MENU_MODE deferred=$packageMode"
        Write-Output ("GENERAL_SHIP_MENU_MODE deferred=" + [int]$shipDeferred)
        Write-Output ("GENERAL_SHULKER_ROOT_MODE enabled=" + [int]($env:TECHCRAFT_QA_SHULKER_ROOT -ceq $qa))
        exit 0
    }
    $env:TECHCRAFT_JAVA_REF = $java
    $env:TEXTURAS_MINECRAFT = $null
    $env:TECHCRAFT_QA_TERRENO = $null
    $env:TECHCRAFT_QA_CIDADE_STREAMING_ROOT = $null
    $env:TECHCRAFT_END_NAVIO_NOVOS_MUNDOS = $null
    $env:TECHCRAFT_END_NAVIO_EXIGIR = $null
    $env:TECHCRAFT_NASCENTES_NOVO_MUNDO = $null
    $env:TECHCRAFT_QA_PHANTOM_ROOT = $qa
    $env:TECHCRAFT_QA_PHANTOM_TIMING = '1'
    $env:TECHCRAFT_QA_PHANTOM_NATURAL = '1'
    $env:TECHCRAFT_QA_END_NATIVO_ROOT = $qa
    $env:TECHCRAFT_QA_CAT_ROOT = if ($cat) { $qa } else { $null }
    # Só T recebe a raiz assinada de avanços; M/N/S já removem QA_*.
    $advanceRootMarker=Join-Path $qa 'qa-avancos-root.txt'
    $advanceWorldMarker=Join-Path $worlds 'qa-avancos/qa-avancos-world.txt'
    $advanceWorld=Join-Path $worlds 'qa-avancos'
    if (Test-Path -LiteralPath $advanceWorld) {
        foreach($marker in @($advanceRootMarker,$advanceWorldMarker,(Join-Path $advanceWorld 'mundo.dvxl'),(Join-Path $advanceWorld 'meta.cfg'))){
            $file=Get-Item -LiteralPath $marker -Force
            if($file.PSIsContainer -or ($file.Attributes -band [IO.FileAttributes]::ReparsePoint)){throw 'Cena de avanços fora da raiz QA.'}
        }
        if((Get-Content -LiteralPath $advanceRootMarker -Raw).Trim() -cne 'TECHCRAFT QA AVANCOS ROOT 1' -or
            (Get-Content -LiteralPath $advanceWorldMarker -Raw).Trim() -cne 'TECHCRAFT QA AVANCOS WORLD 1'){throw 'Marcadores de avanços não conferem.'}
        $env:TECHCRAFT_QA_AVANCOS=$qa
    }else{$env:TECHCRAFT_QA_AVANCOS=$null}
    $env:TECHCRAFT_UPDATE_URL = 'off'
    $env:TECHCRAFT_QA_ICONES = '1'
    # Correção de luz só na sessão T desta identidade; M continua A/B
    # com a mesma iluminação, N/S e exe comum não recebem o par.
    if($manifest.PSObject.Properties['relight_qa'] -and $manifest.relight_qa -ceq $true){
        $env:TECHCRAFT_QA_LIGHT_CLOSURE='1'
        $env:TECHCRAFT_QA_DIRECT_SKY='1'
    }
    if($ProvarProcesso){Invoke-GeralProcessProof $PSScriptRoot $exe $qa 'T';exit 0}
    $game = Start-GeralGame $PSScriptRoot $exe $qa 'T'
    exit $game.ExitCode
} catch {
    Write-Host $_.Exception.Message
    exit 1
}
