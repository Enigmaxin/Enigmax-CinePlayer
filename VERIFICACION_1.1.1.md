# Enigmax CinePlayer 1.1.1 — verificación del 11/12/2026

## Cambios

- Configuración queda con Idioma, Ajustes y su alcance, Controles y mando, Presentación de controles y Cambiar modo de visualización. Se retiran los accesos repetidos, conservando las funciones en sus menús propios y el acceso manual al selector gráfico. No se recolocan esos menús.
- La sonda --probe reconoce sesiones de solo audio por la salida real y el reloj. Genera el informe de decodificación sin intentar una captura de vídeo inexistente; no modifica la reproducción normal.
- En Blu-ray directo se aplica hr-seek-demuxer-offset=5 como opción local al archivo. Aporta hasta cinco segundos de lectura previa al buscar; el motor descarta los fotogramas anteriores al destino. No introduce ese coste durante la reproducción continua, ni modifica la ruta MVC, los menús nativos o los archivos MKV posteriores.
- Versión 1.1.1 en Cargo, bloqueo de dependencias y recursos del EXE. Motores, DLL, JRE y códecs sin cambios respecto al conjunto validado en 1.1.0.

## Resultados

Formato, Clippy con advertencias como errores y compilación release: aprobados.
La batería general ejecutada secuencialmente aprueba 59 pruebas del núcleo y 92 de la aplicación: **151 aprobadas, 0 fallidas**. Las 22 especiales marcadas ignored no se cuentan como aprobadas en esa batería.

Se ejecutan además, con filtro comprobado y una prueba seleccionada por proceso:

- Cuatro ciclos audio/vídeo: no se reutiliza el estado de disponibilidad del archivo anterior y el reloj de audio avanza. Configuración mantiene cinco entradas únicas en los nueve idiomas.
- Nueve búsquedas ISO en tres aperturas: 123,5 s → 123,498389 s; 35,25 s → 35,285267 s; 245,75 s → 245,745511 s. Tolerancia explícita de 0,15 s. Al cambiar al MKV, la opción de lectura previa vuelve a 0.
- Tres ejecuciones independientes de guardar/reabrir la ISO y recargar sus transportes base y MVC: posición, título, pausa y pistas preservados.
- Seis casos de disco/recursos: cancelación en dos ISO, panel de navegación repetido cinco veces en cada una, UHD BD-J y recursos GDI.
- Siete casos adicionales: transiciones de calidad MVC, reemplazo/cierre MVC acotados, diez ciclos de creación/destrucción del motor y cuatro mediciones de reproducción.

La batería general incluye las 153 transiciones de calidad en directo, pruebas de PGS/SRT/ASS, menús por ambos ojos, cambios de formato, sincronía, audio, color SDR/HDR y pantalla completa 3840×2160 con DPI 144. Las pruebas nuevas de sesión se incluyen también en la batería general; no se presentan como casos únicos adicionales cuando se repiten de forma focalizada.

## Observaciones de fluidez y recursos

Ventanas de observación de aproximadamente 16 segundos, en este equipo. Cero descartes en los cuatro casos medidos. Se usa D3D11VA cuando el motor lo informa como disponible.

| Muestra | Descartes salida / decodificador | CPU de un núcleo | Memoria privada máxima |
|---|---|---|---|
| 4K HDR10 → SDR | 0 / 0 | 2.1 % | 1130.4 MiB |
| Full-SBS | 0 / 0 | 7.8 % | 465.5 MiB |
| Anaglifo y ajustes de subtítulos | 0 / 0 | 4.0 % | 569.6 MiB |
| AV1 | 0 / 0 | 3.3 % | 181.4 MiB |

CPU referida a un núcleo, no al procesador completo. La memoria incluye asignaciones y cachés del motor/controlador y varía con la carga y el entorno gráfico. No se atribuye a estos cambios una reducción de memoria o CPU no demostrada por una comparación controlada. El reloj se sondea periódicamente: su intervalo no equivale a una medida física de cada fotograma enviado por HDMI.

Tras el calentamiento, los diez ciclos de vida del motor mantienen estables los contadores kernel/GDI/USER en el ensayo; esto no constituye una prueba general de ausencia de fugas.

## Regresión de búsqueda ISO

Antes de la corrección se reprodujo 123,5 → 125,792344 s. Una lectura previa de un segundo corrigió ese destino, pero el nuevo test detectó otro desvío en 245,75 s, por lo que esa primera variante no se entrega. Con cinco segundos pasan los nueve saltos y las tres pruebas completas de reanudación. Los registros fallidos iniciales se conservan separados. Se confirma la corrección en estas muestras, sin atribuir de forma demostrada el origen preciso al índice CLPI, a libbluray o al demultiplexor.

## Integridad y alcance

Diez archivos originales de configuración e historial conservan sus tamaños y SHA-256, sin archivos adicionales. Cinco ISO autorizadas conservan tamaño y fecha de modificación. Se comprueban todos los hashes de las DLL del inventario del motor. Las pruebas usan directorios temporales propios; no se editan los medios originales.

El ZIP portátil supera la validación de sus 462 archivos, manifiesto, versión y hashes. Pasan seis sondas desde una extracción aislada y con PATH limitado a Windows: PGS 2D/anamórfico, SRT con WASAPI, ASS 3D, SVG/texto y MP3 sin vídeo. Las cinco sondas de imagen producen captura; la de MP3 produce el informe real del decodificador sin imagen ficticia. El directorio temporal se retira al terminar. Los hashes finales y la verificación remota se registran en el informe de publicación.

No se garantiza ausencia universal de errores. Las mediciones no sustituyen una película completa, ni certifican todos los equipos, receptores HDMI, televisores HDR, Quest/Virtual Desktop, variantes de medios o aplicaciones BD-J. No se añaden soporte de cifrado, menús Blu-ray 3D ni códecs que el usuario no ha seleccionado. El EXE no tiene firma Authenticode.
