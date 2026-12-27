param(
    [string]$OutputDirectory=(Split-Path $PSScriptRoot -Parent),
    [string]$ExecutablePath
)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
. (Join-Path $PSScriptRoot 'src/update_package.ps1')
$version=[regex]::Match([IO.File]::ReadAllText((Join-Path $PSScriptRoot 'Cargo.toml')),'(?m)^version\s*=\s*"(\d+\.\d+\.\d+)"').Groups[1].Value
if (!$version) {throw 'No se pudo leer la versión'}
$executable = if ($ExecutablePath) {
    $resolved = (Resolve-Path -LiteralPath $ExecutablePath -ErrorAction Stop).Path
    if ([Diagnostics.FileVersionInfo]::GetVersionInfo($resolved).FileVersion -cne $version) {
        throw 'El ejecutable alternativo no corresponde a la versión vigente'
    }
    $resolved
} else { Get-PayloadTarget $PSScriptRoot 'EnigmaxCinePlayer.exe' }
$output=[IO.Path]::GetFullPath($OutputDirectory)
[void][IO.Directory]::CreateDirectory($output)
$package=Join-Path $output "Enigmax-CinePlayer-Portable-$version-windows-x64.zip"
if (Test-Path -LiteralPath $package) {throw "El paquete ya existe: $package. Retíralo explícitamente antes de volver a empaquetar."}
$files=@('EnigmaxCinePlayer.exe','libmpv-2.dll','assets/enigmax_controls.lua','LICENSE.txt','README.md','DEPENDENCIAS.md','INSTALACION.txt','ACTUALIZACIONES.md','FUENTES.md')
$files+=Get-ChildItem -LiteralPath (Join-Path $PSScriptRoot 'runtime') -File -Filter '*.dll' | ForEach-Object {'runtime/'+$_.Name}
foreach ($directory in @('runtime/java','runtime/bdj')) {
    $tree=Join-Path $PSScriptRoot $directory
    if (!(Test-Path -LiteralPath $tree -PathType Container)) {throw "Falta el entorno privado: $directory"}
    $files+=Get-ChildItem -LiteralPath $tree -Recurse -File | ForEach-Object {$_.FullName.Substring($PSScriptRoot.Length+1).Replace('\','/')}
}
$files+=Get-ChildItem -LiteralPath (Join-Path $PSScriptRoot 'licencias') -File | ForEach-Object {'licencias/'+$_.Name}
$hashes=@(foreach ($f in ($files | Sort-Object -Unique)) {
    $p=if($f -ceq 'EnigmaxCinePlayer.exe'){$executable}else{Get-PayloadTarget $PSScriptRoot $f}
    [pscustomobject]@{path=$f;bytes=(Get-Item -LiteralPath $p).Length;sha256=Get-Sha256 $p}
})
$manifest=Join-Path $PSScriptRoot 'package.manifest.json'
$payload=[pscustomobject]@{format=1;version=$version;files=$hashes}
if (!$ExecutablePath) { Assert-PayloadFiles $PSScriptRoot $payload }
[IO.File]::WriteAllText($manifest,($payload | ConvertTo-Json -Depth 5),[Text.UTF8Encoding]::new($false))
$partial=$package+'.partial'
if (Test-Path -LiteralPath $partial) {throw "Paquete parcial pendiente: $partial"}
$zip=[IO.Compression.ZipFile]::Open($partial,[IO.Compression.ZipArchiveMode]::Create)
try {
    foreach ($f in @($hashes | ForEach-Object {$_.path})+@('package.manifest.json')) {
        $source=if($f -ceq 'EnigmaxCinePlayer.exe'){$executable}else{Join-Path $PSScriptRoot $f}
        $null=[IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip,$source,$f,[IO.Compression.CompressionLevel]::Optimal)
    }
} finally {$zip.Dispose()}
# Verify every file again from the resulting archive, before it becomes current.
$stage=Join-Path $output ('.enigmax-update-'+[Guid]::NewGuid().ToString('N'))
try {
    $null=Expand-ValidatedPayload $partial $stage $version
    [IO.File]::Move($partial,$package)
} finally {Remove-OwnedStage $stage $output}
if (!$ExecutablePath) {
    # Keep the local inventory in sync with the validated portable payload.
    $inventory = foreach ($entry in $hashes) { "$($entry.sha256)  $($entry.path)" }
    [IO.File]::WriteAllText((Join-Path $PSScriptRoot 'SHA256SUMS.txt'), ($inventory -join "`n")+"`n", [Text.UTF8Encoding]::new($false))
}
$sum=Get-Sha256 $package
[IO.File]::WriteAllText($package+'.sha256',"$sum  $([IO.Path]::GetFileName($package))`n",[Text.UTF8Encoding]::new($false))
Write-Output "ZIP portátil verificado: $package"

# Public static release asset: clients do not consume the GitHub REST quota.
$update=[ordered]@{format=1;tag_name="v$version";draft=$false;prerelease=$false;assets=@(@{name=[IO.Path]::GetFileName($package);size=(Get-Item -LiteralPath $package).Length;digest="sha256:$sum";browser_download_url="https://github.com/Enigmaxin/Enigmax-CinePlayer/releases/download/v$version/$([IO.Path]::GetFileName($package))"})}
[IO.File]::WriteAllText((Join-Path $output 'Enigmax-CinePlayer-update.json'),($update | ConvertTo-Json -Depth 5),[Text.UTF8Encoding]::new($false))
