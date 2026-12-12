# Fuentes correspondientes de 1.2.0

El motor utiliza compilaciones propias compartidas de mpv y FFmpeg. Las otras DLL proceden de paquetes UCRT64 de MSYS2 validados con PGP. El inventario exacto, versiones y SHA-256 están en licencias/engine-manifest.txt; los avisos de terceros, en licencias/third-party-runtime.txt y las licencias individuales.

La distribución se prepara con tres paquetes de fuentes, innecesarios para ejecutar el reproductor:

- Enigmax-CinePlayer-Sources-1.2.0.zip: código del reproductor y puente MVC/UDF, instantáneas completas de mpv/FFmpeg, scripts de compilación y fuentes vendorizadas de las dependencias Cargo del reproductor, libdovi, rav1e y librsvg, con sus archivos de bloqueo.
- Enigmax-CinePlayer-Dependency-Sources-1.2.0.zip: los archivos fuente MSYS2, recetas PKGBUILD, parches, metadatos y hashes del motor, sin cambios. Incluye las fuentes y metadatos exactos de las actualizaciones dav1d, Expat y Pango.
- Enigmax-CinePlayer-Java-Sources-1.2.0.zip: las fuentes oficiales exactas de OpenJDK/Temurin 17.0.21.1+2, su SHA-256 y procedencia.

Entrega local 1.2.0. Se recompila el reproductor. El motor conserva las revisiones validadas en 1.1.0; el entorno BD-J y sus fuentes se mantienen desde 1.0.8. Los suplementos de dependencias y Java son idénticos a los publicados en 1.1.0 y 1.0.8, respectivamente, y se reutilizan sus enlaces públicos y SHA-256 sin volver a subirlos. El archivo Dependency-Sources-reference-1.2.0.json identifica los enlaces exactos y sus equivalentes locales. Se conservan el JRE oficial Temurin 17.0.21.1+2, sus avisos originales y dos JAR compilados desde libbluray 1.5.0. build-bdj.ps1 documenta y aplica la corrección de URI de archivos Windows (espacios, caracteres no ASCII y #) antes de compilar las clases. El tarball original libbluray-1.5.0.tar.xz se encuentra en el archivo fuente MSYS2 correspondiente. El JRE no se recompila localmente. Su archivo oficial de fuentes y SHA-256 se incluyen en dependency-sources/java/ dentro del suplemento Java.

Distribución oficial de Java: https://github.com/adoptium/temurin17-binaries/releases/tag/jdk-17.0.21.1%2B2 . Fuentes: OpenJDK17U-jdk-sources_17.0.21.1_2.tar.gz, SHA-256 8f1f079f28e006318c4f79f0736dbc1300cb4a07f8b7e3ff4d8efc3ef914ea73.

Verifica los SHA-256 antes de extraer. Cada paquete es un ZIP independiente; extrae los tres en la misma carpeta para obtener fuentes/ y dependency-sources/. No son volúmenes de un archivo dividido. Consulta fuentes/EnigmaxCinePlayer/COMPILAR.md.

Revisiones del motor:

- mpv: b0841e8c4d156b8403dc1876c4cbd9011eb583f3
- FFmpeg: 74e4393595cf2b5857f0da925c4e0dd74ea306e5
- edge264-mvc v2026.12.04: b37abb3a3012496ee89dfcf515cb400a16c067c6

Se incluyen recetas y fuentes; no se afirma reproducibilidad binaria bit a bit ni una auditoría jurídica independiente. Los compiladores y las bibliotecas del sistema operativo no se incluyen en el paquete portátil. El ejecutable no tiene firma Authenticode.
