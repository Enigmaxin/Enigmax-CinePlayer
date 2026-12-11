# Enigmax CinePlayer 1.1.0 — revisión de inicio y componentes

## Revisión local del 11/12/2026 — Configuración y compatibilidad

Se conserva la versión 1.1.0. No se publica esta revisión en GitHub en esta tarea.
Configuración queda con Idioma, Ajustes y su alcance, Controles y mando,
Presentación de controles y Cambiar modo de visualización. Se retiran los accesos
repetidos a recientes, continuar, deshacer, reproducción, imagen/calidad, audio,
subtítulos y la ayuda de navegación de primer nivel. La ayuda permanece dentro
de Controles y mando; se conserva el acceso manual al selector gráfico por
indicación expresa del usuario. No se cambian los menús propios de esas funciones.

Formato Rust, Clippy con advertencias como errores y compilación release: pasan.
Cuatro pruebas focalizadas pasan y seleccionan realmente una prueba cada una:
accesibilidad de todas las acciones, menú de la barra, navegación estéreo por
ambos ojos y recursos GDI. Pasan cuatro sondas con PGS 2D/anamórfico, SRT/WASAPI
y ASS 3D. También se decodifican JPEG sin pérdidas en JPG y AVI LJPG y se comprueba
reproducción normal de MP3 sin vídeo durante más de tres segundos con WASAPI.
La sonda genérica --probe depende de dimensiones de vídeo y no sirve para probar
ese audio aislado: su timeout no se cuenta como aprobado ni como incompatibilidad
del MP3. Se mantiene la herramienta; no se amplían formatos en esta revisión.

La auditoría de DLL identifica los códecs sin decodificador y distingue LCEVC
parcial y JPEG Lossless atendido por MJPEG. El registro no demuestra compatibilidad
universal con cada archivo/variante. Inventario y detalles privados en
work/validacion-1.1.0-menus-formatos-2026-12-11. Bibliotecas, configuración e historial
originales sin cambios. No se repite en esta revisión la batería completa de
149 pruebas del día anterior; su evidencia histórica se conserva a continuación.

## Revisión anterior del 10/12/2026 — motores sin cambios desde esa validación

Revisión local del 10 de diciembre de 2026. Se conserva 1.1.0 tanto en Cargo
como en los recursos del EXE. Sin instalador ni publicación GitHub en esta tarea.

## Cambios

Se retira únicamente el botón Configuración de la pantalla inicial. Permanecen
Abrir, Continuar último vídeo y Recientes, centrados. Configuración sigue en el
menú principal. Se actualiza la prueba de geometría con resoluciones de 160×100
hasta 8192×8192 y se comprueba que no existe el botón retirado.

Componentes actualizados y fijados:

| Componente | Versión / revisión |
|---|---|
| mpv | 0.42.0, b0841e8c4d156b8403dc1876c4cbd9011eb583f3 |
| FFmpeg | 9.1, 74e4393595cf2b5857f0da925c4e0dd74ea306e5 |
| edge264-mvc | v2026.12.04, b37abb3a3012496ee89dfcf515cb400a16c067c6 |
| dav1d | 1.5.5-1 |
| Expat | 2.11.0-1 |
| Pango | 1.59.0-1 |

La comparación Git muestra que las revisiones anteriores de mpv/FFmpeg ya
contenían prácticamente el código de estas etiquetas estables: los commits
intermedios solo formalizan la versión/documentación. No se atribuye a ese
cambio de etiqueta una mejora de calidad ni de rendimiento.

MVC sí cambia código: correcciones de emparejado de vistas, transiciones 3D/2D
y tratamiento de secuencias dañadas. Su cabecera pública es idéntica a la anterior.
Se conserva la base x86-64 genérica y selección de variantes v2/v3 en ejecución;
no se compila exclusivamente para la CPU de este equipo. dav1d incorpora
correcciones/optimizaciones AV1; Expat incorpora correcciones de seguridad. Se añade Pango 1.59.0 por el
desbordamiento de memoria CVE-2026-147323 identificado en la revisión final.
Se repite la batería general tras incorporarlo.
No se afirma haber medido una mejora universal frente al binario anterior.

Se mantienen libplacebo 7.387.0, libass 0.17.5, libbluray 1.5.0 y Temurin
17.0.21.1+2, comprobados como versiones estables vigentes en sus fuentes oficiales.
Otras actualizaciones disponibles se han inventariado; no se sustituyen en bloque
DLL de codificación, herramientas o dependencias con cambios de ABI sin una
necesidad validada. En particular, no se introduce OpenSSL 4 ni otras bibliotecas sin validar. El actualizador de la aplicación usa HTTPS del sistema.

Se recompilan motor y puente juntos. Se conserva y reaplica el parche propio de
subtítulos/paralaje; su SHA está en licencias/engine-manifest.txt. Se resuelven
las importaciones de 125 DLL y se prueba su carga en un proceso nativo limpio.
Las DLL dav1d/Expat/Pango conservan todas las exportaciones previas. Sus paquetes
oficiales tienen firma PGP válida y sus fuentes PKGBUILD coinciden con BUILDINFO.
Las herramientas MSYS2 no reciben una actualización parcial: se usa un sysroot
separado para esas bibliotecas. No se añaden servicios ni hilos residentes.

## Comprobaciones ejecutadas

- Formato Rust, Clippy con advertencias como errores y compilación release: pasan.
- General secuencial: 59 pruebas del núcleo y 90 de aplicación, cero fallos.
  Las 21 especiales omitidas por esa tanda no se cuentan como aprobadas.
- Geometría y UX focalizadas: 11 ejecuciones aprobadas; son subconjunto de las
  pruebas generales, no 11 pruebas adicionales distintas.
- La general valida 153 cambios de calidad al vuelo, pistas, HDR/SDR, selección
  de ojos, proyección SBS/OU/anaglifo, subtítulos SRT/ASS/PGS y pantalla completa
  3840×2160 con DPI 144 en ambos renderizadores. Incluye la matriz de audio y
  comprobaciones de menús, persistencia, cancelación y liberación de recursos.
- Cuatro pruebas C del puente: lectura cancelable, Annex B, detección MVC y
  política de frecuencias: pasan. Contrato API upstream MVC, vistas, flush,
  timestamps y modo multihilo: PASS.
- Seis comprobaciones de disco aisladas: cancelación y navegación repetida en
  dos ISO HDMV, una ISO UHD BD-J y recursos GDI: pasan.
- Dos comprobaciones MVC reales: siete cambios de calidad conservando transporte,
  y sustitución/cancelación/cierre repetidos: pasan.
- Dos decodificaciones AV1 completas por software, forzando libdav1d, con 8 y
  10 bits: EOF correcto y sin error. Se comprueba el decodificador seleccionado.
- Cuatro mediciones de reproducción de 16 segundos, tras calentamiento:

| Muestra | Descartes salida / decodificador | CPU de un núcleo | Memoria privada máxima |
|---|---:|---:|---:|
| 4K HDR → SDR | 0 / 0 | 7.7 % | 509.0 MiB |
| Full-SBS | 0 / 0 | 11.6 % | 267.3 MiB |
| Anaglifo con 63 cambios de subtítulos | 0 / 0 | 9.3 % | 493.8 MiB |
| AV1 | 0 / 0 | 11.5 % | 168.7 MiB |

Son mediciones cortas del equipo actual, con D3D11VA y gpu-next. El porcentaje
CPU está referido a un núcleo, no al total del procesador. La memoria incluye
los buffers necesarios para esa muestra; no es una promesa para todas las películas.
Los contadores no equivalen a medir físicamente cada presentación de la pantalla.
No se ha hecho una comparación A/B controlada con el motor anterior.

El ZIP portátil se extrae de forma aislada y verifica sus 462 archivos por tamaño
y SHA-256, con PATH sin herramientas de desarrollo. Cinco sondas del EXE
empaquetado pasan: PGS 2D, PGS anamórfico, SRT con audio WASAPI real, ASS 3D y texto SVG renderizado con Pango.
Se verifican sin cambios los hashes de diez archivos de ajustes/historial.
Cinco ISO originales conservan tamaño y fecha; no se calculan hashes completos
de esos discos ni se modifican vídeos, ISO o subtítulos del usuario.

## Límites

No se certifica ausencia absoluta de defectos ni todas las combinaciones de GPU,
TV, receptor, HDR/Dolby Vision, mandos o Quest/Virtual Desktop. Las pruebas de
color con patrones no sustituyen una calibración física. El fallo ISO previo de
reanudación 123,5 → 125,792344 segundos sigue pendiente y no se presenta corregido
por esta actualización. No se añaden CLPI, OpenXR, descifrado ni menús Blu-ray 3D.
El intermitente histórico de metadatos no se considera resuelto por pasar esta tanda.

Detalles y registros privados: work/validacion-1.1.0-componentes-2026-12-10.

## Referencias oficiales consultadas

- https://github.com/mpv-player/mpv/releases/tag/v0.42.0
- https://ffmpeg.org/download.html
- https://github.com/jens-duttke/edge264-mvc/releases/tag/v2026.12.04
- https://chromium.googlesource.com/external/github.com/videolan/dav1d/+/refs/tags/1.5.5
- https://libexpat.github.io/doc/news/
- https://security-tracker.debian.org/tracker/CVE-2026-147323
- https://github.com/libass/libass/releases
- https://github.com/haasn/libplacebo/releases
- https://download.videolan.org/pub/videolan/libbluray/
- https://github.com/adoptium/temurin17-binaries/releases
