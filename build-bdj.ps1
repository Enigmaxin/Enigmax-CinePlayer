param(
    [string]$ToolsPath=(Join-Path $PSScriptRoot '../../work/tools'),
    [string]$SourcePath=(Join-Path $PSScriptRoot '../../work/build/bdj-source/libbluray-1.5.0')
)
$ErrorActionPreference='Stop'
# Source: libbluray-1.5.0.tar.xz, SHA256 f676408e91a5d321abf8b8d4dfdae36205c297dab5c54c3ec519639025f474a2.
# This builds Java only; no replacement of the verified native libbluray DLL.
$tools=[IO.Path]::GetFullPath($ToolsPath)
$source=[IO.Path]::GetFullPath($SourcePath)
$java=Join-Path $tools 'jdk17/bin/java.exe'
$ant=Join-Path $tools 'apache-ant-1.10.18'
$class=Join-Path $source 'src/libbluray/bdj/java/org/videolan/BDJClassLoader.java'
$text=[IO.File]::ReadAllText($class)
$old='return new URL(url);'
$new='return new File(cachePath + dir).toURI().toURL();'
if ($text.Contains($old)) {
    # Encode spaces, non-ASCII and # in Windows file URLs. A raw # truncates
    # URLClassLoader paths and otherwise makes valid disc Xlets disappear.
    [IO.File]::WriteAllText($class,$text.Replace($old,$new),[Text.UTF8Encoding]::new($false))
} elseif (!$text.Contains($new)) { throw 'Fuente BD-J no reconocida' }
$build=Join-Path $tools '../build/bdj-classes'
$dist=Join-Path $PSScriptRoot 'runtime/bdj'
& $java "-Dant.home=$ant" -classpath (Join-Path $ant 'lib/ant-launcher.jar') org.apache.tools.ant.launch.Launcher `
    -f (Join-Path $source 'src/libbluray/bdj/build.xml') "-Dbuild=$build" "-Ddist=$dist" `
    '-Dsrc_awt=;java-j2se;java-build-support' "-Djavac_path=$tools/jdk17/bin/javac.exe" `
    '-Djavac_arg=-Xlint:-deprecation' '-Dversion=j2se-1.5.0' '-Djava_version_asm=1.7' '-Djava_version_bdj=1.7'
if ($LASTEXITCODE -ne 0) { throw 'Fallo al compilar las clases BD-J' }
