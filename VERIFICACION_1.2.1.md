# CinePlayer 1.2.1 · Verificación local

Windows 11 x64. Versión optimizada con dependencias bloqueadas. Formato, análisis estático de Rust con advertencias tratadas como errores y compilación del selector C con -Werror.

- all — core, application
- new — mixed-sessions, locale-config, exact-disc, resume-full
- disc — cancel-iso-1, disc-ui-1, cancel-iso-2, disc-ui-2, disc-bdj, gdi
- extended — mvc-live, mvc-lifetime, resource-lifetimes, hdr-pacing, sbs-pacing, anaglyph-subs-pacing, av1-pacing

60 pruebas del núcleo y 102 de la aplicación aprobadas en la tanda general. 22 especiales omitidas por defecto. Se ejecutaron aparte 17 casos complementarios, algunos repetidos, y una prueba adicional de Ayuda añadida después de la tanda general. Esta última activa el panel de Ayuda, selecciona Controles y mando, asigna F2, comprueba los cuatro atajos guardados y verifica que se mantienen el archivo y la pausa.

Configuración sin accesos duplicados en nueve idiomas. Visibilidad permanente y tiempos excluyentes, persistencia de ajustes rápidos. Selector gráfico con cinco botones en Full SBS, HSBS, Full OU y HOU, paso por gafas, retorno y elección 2D desde el ZIP. Imágenes ilustrativas, sin procesar la película para las miniaturas.

Seis pruebas del portátil, con comprobación de 462 archivos. SRT con audio, PGS en dos modos, ASS 3D, SVG y MP3 sin imagen. Dos discos Blu-ray con menús, UHD BD-J y MVC en pruebas independientes. La composición Frame Packing no activa por sí misma HDMI 3D.

## Mediciones de 16 segundos

| Caso | CPU de un núcleo | Descartes de vídeo | Descartes de decodificación | Decodificación |
|---|---:|---:|---:|---|
| hdr | 16.89 % | 0 | 0 | d3d11va |
| sbs | 3.12 % | 0 | 0 | d3d11va |
| anaglyph-subs | 14.06 % | 0 | 0 | d3d11va |
| av1 | 15.33 % | 0 | 0 | d3d11va |

La prueba de anaglifo cambia los ajustes de SRT durante la reproducción. El tiempo de CPU es del proceso de ensayo, varía con la carga del equipo y no prueba un ahorro frente a otra versión. Los ciclos del motor y de los menús permiten detectar crecimiento de recursos durante el ensayo. Sin validación física en visores, TV 3D o receptor HDMI, ni garantía de ausencia universal de fallos.

SHA-256 portátil — 23926308e9da98edb434047df95d1571e020f447273284ad6e5905898bed0efc
