# Fuentes correspondientes de 1.4.1

## Ampliación de formatos 1.4.0

Usa native/build-extra-codecs.sh en UCRT64 antes de native/build-engine.sh. Las revisiones exactas se comprueban en el script. Fuentes adicionales de https://github.com/pkuvcl/davs2, https://github.com/uavs3/uavs3d y https://github.com/OpenVisualCloud/SVT-JPEG-XS . Se incorporan los paquetes firmados mingw-w64-ucrt-x86_64-codec2 (1.2.0-2), xevd (0.5.0-2), libcdio (2.4.0-1) y libcdio-paranoia (10.2+2.0.2-2) de MSYS2. Aplica native/mpv-subtitle-stereo.patch a mpv. El script de motor aplica native/ffmpeg-sacd.patch y copia native/sacd.c a libavformat. El manifiesto de motor identifica los archivos incluidos. Los paquetes de fuentes de la publicación anterior no cubren estos cambios.

Para esta entrega se añade libdvdread 7.1.1 de https://download.videolan.org/pub/videolan/libdvdread/7.1.1/libdvdread-7.1.1.tar.xz con SHA-256 a0d47876548bec806774bbf8dbf20bb19ba139464383156b32eb8e59915b90a9. La receta está en native/build-dvd.sh. Se usa libdvdnav de mingw-w64-ucrt-x86_64-libdvdnav 7.0.0-2 y roxmltree 0.20.0 de crates.io. El ZIP de fuentes 1.4.1 añade estos paquetes en fuentes/extra, con los archivos firmados de MSYS2. Tras verificar el SHA-256 del ZIP, usa fuentes/extra como primer argumento de native/build-extra-codecs.sh.


El motor utiliza compilaciones propias compartidas de mpv y FFmpeg. Las otras DLL proceden de paquetes UCRT64 de MSYS2 validados con PGP. El inventario exacto, versiones y SHA-256 están en licencias/engine-manifest.txt; los avisos de terceros, en licencias/third-party-runtime.txt y las licencias individuales.

La distribución se prepara con tres paquetes de fuentes, innecesarios para ejecutar el reproductor:

- Enigmax-CinePlayer-Sources-1.4.1.zip: código del reproductor y puente MVC/UDF, instantáneas completas de mpv/FFmpeg, scripts de compilación y fuentes vendorizadas de las dependencias Cargo del reproductor, libdovi, rav1e y librsvg, con sus archivos de bloqueo.
- Enigmax-CinePlayer-Dependency-Sources-1.3.0.zip: los archivos fuente MSYS2, recetas PKGBUILD, parches, metadatos y hashes del motor, sin cambios. Incluye las fuentes y metadatos exactos de las actualizaciones dav1d, Expat, Pango, HarfBuzz, Fontconfig, Little CMS, GnuTLS, leancrypto, libarchive y zlib.
- Enigmax-CinePlayer-Java-Sources-1.0.8.zip: las fuentes oficiales exactas de OpenJDK/Temurin 17.0.21.1+2, su SHA-256 y procedencia.

El manifiesto de fuentes enlaza los dos suplementos ya publicados que se reutilizan en 1.4.1. El suplemento de dependencias incorpora los nuevos paquetes firmados y sus fuentes. Se conservan el JRE oficial Temurin 17.0.21.1+2, sus avisos originales y dos JAR compilados desde libbluray 1.5.0. build-bdj.ps1 documenta y aplica la corrección de URI de archivos Windows (espacios, caracteres no ASCII y #) antes de compilar las clases. El tarball original libbluray-1.5.0.tar.xz se encuentra en el archivo fuente MSYS2 correspondiente. El JRE no se recompila localmente. Su archivo oficial de fuentes y SHA-256 se incluyen en dependency-sources/java/ dentro del suplemento Java.

Distribución oficial de Java: https://github.com/adoptium/temurin17-binaries/releases/tag/jdk-17.0.21.1%2B2 . Fuentes: OpenJDK17U-jdk-sources_17.0.21.1_2.tar.gz, SHA-256 8f1f079f28e006318c4f79f0736dbc1300cb4a07f8b7e3ff4d8efc3ef914ea73.

Verifica los SHA-256 antes de extraer. Cada paquete es un ZIP independiente; extrae los tres en la misma carpeta para obtener fuentes/ y dependency-sources/. No son volúmenes de un archivo dividido. Consulta fuentes/EnigmaxCinePlayer/COMPILAR.md.

Revisiones del motor:

- mpv: b0841e8c4d156b8403dc1876c4cbd9011eb583f3
- FFmpeg: 74e4393595cf2b5857f0da925c4e0dd74ea306e5
- edge264-mvc v2026.12.22: 91e2b57c9fcec72839f2193ba1f6cdc9996116be

Se incluyen recetas y fuentes; no se afirma reproducibilidad binaria bit a bit ni una auditoría jurídica independiente. Los compiladores y las bibliotecas del sistema operativo no se incluyen en el paquete portátil. El ejecutable no tiene firma Authenticode.
