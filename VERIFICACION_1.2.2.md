# Enigmax CinePlayer 1.2.2 · Validación local en Windows 11 x64

Compilación optimizada con dependencias bloqueadas. Formato y Clippy con advertencias tratadas como errores. 61 pruebas del núcleo y 105 de aplicación aprobadas, sin fallos en la pasada final. 22 pruebas especiales omitidas por defecto. Los casos adicionales pueden repetir pruebas generales o especiales con otros archivos.

En la primera ejecución fallaron dos pruebas por el desplazamiento de listas sin coordenadas. Se corrigió la ruta de rueda y se repitió la batería completa. Se validaron 153 transiciones de calidad, cambios de pista, paralaje desde ambos ojos, posición y tamaño en cinco proyecciones y restablecimiento por doble clic.

## Pruebas complementarias

- mixed-sessions, locale-config, exact-disc, resume-full
- cancel-iso-1, disc-ui-1, cancel-iso-2, disc-ui-2, disc-bdj, gdi, menu-probe, disc-handles, early-close, mvc-eyes, mvc-scrub
- mvc-live, mvc-lifetime, resource-lifetimes, hdr-pacing, sbs-pacing, anaglyph-subs-pacing, av1-pacing

ZIP portátil con 462 archivos verificados. Casos aprobados — svg-text, pgs-2d, pgs-anamorphic, srt-audio, ass3d-original, audio-only.

## Medición de reproducción en este equipo

| Muestra | CPU equivalente a un núcleo | Pico privado MiB | Descartes de vídeo | Descartes del decodificador | Decodificación |
|---|---:|---:|---:|---:|---|
| hdr | 12.21 % | 491.9 | 0 | 0 | d3d11va |
| sbs | 15.92 % | 271.9 | 0 | 0 | d3d11va |
| anaglyph-subs | 19.43 % | 439.4 | 0 | 0 | d3d11va |
| av1 | 12.79 % | 169.2 | 0 | 0 | d3d11va |

Muestras de unos 16 segundos. Los contadores del motor no miden la latencia del visor ni garantizan la cadencia física del televisor. El consumo puede variar con la carga del equipo. No se han certificado otras GPU, televisores ni Quest 3 con Virtual Desktop.

El agrupamiento de listas Blu-ray usa duraciones similares y el identificador MPLS. No demuestra el orden de episodios ni la edición cinematográfica. No se han verificado todos los errores posibles de BD-J, el diálogo de recuperación en cada tipo de fallo o todos los casos de desconexión de unidades.
