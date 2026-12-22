# Enigmax CinePlayer 1.2.4 · Validación local para Windows x64

## Perfil Gafas XR

Actívalo en **Configuración → Presentación de controles → Gafas XR**. La selección se guarda. Estándar o TV / VR permiten salir del perfil. El tamaño y la duración de los controles siguen siendo ajustables. El panel flotante ocupa el 55 % del ancho por ojo y se centra al 64 % de la altura. A 1920 × 1080 por ojo, en tamaño normal el dibujo pasa de 1920 × 250 a 1056 × 224 píxeles por ojo (50,7 % menos superficie de interfaz). No implica una reducción equivalente de CPU o GPU. Con el ajuste estándar se oculta en dos segundos con cualquier salida XR. Se respetan los tiempos personalizados nuevos y los anteriores distintos de 450 ms. La configuración anterior no permitía distinguir una elección explícita de 450 ms del valor de fábrica. En 2D, en vistas de un solo ojo y en anaglifo aparece un único panel. En SBS, OU y Frame Packing aparece una copia por ojo. La selección del perfil es independiente del formato de la película.

## Extensión a todas las salidas

Se verificaron los botones de Audio, Subs y Opciones y el arrastre de tiempo y volumen con una sola vista. En 2D y anaglifo se comprobó la navegación por submenús, el centrado horizontal y el retorno a Estándar. Las pruebas de superposición de subtítulos incluyen ahora esas dos salidas. En la extracción temporal del ZIP se abrió el reproductor con muestras 2D y UHD HDR10 y se comprobó visualmente el panel único. La comprobación de HDR10 se refiere a los controles, no a una medición de color. No se validaron todas las combinaciones de GPU y pantalla, Dolby Vision ni discos físicos en esta tanda.

## Comprobaciones

- Compilación optimizada con dependencias bloqueadas, formato y Clippy sin advertencias. Última ejecución secuencial con 62 pruebas del núcleo y 116 de aplicación aprobadas, sin fallos. La batería general omite 23 pruebas especiales. Se ejecutó también por separado la de zoom con bandas sintéticas.
- Geometría y pulsaciones en los dos ojos, arrastre de tiempo y volumen, dos tamaños, separación entre imagen y controles, proyección idéntica en ambos ojos para las muestras de resolución par. Verificación del dibujo para SBS 3840 × 1080 y 1920 × 1080, OU 1920 × 2160 y Frame Packing 1920 × 2205.
- Pruebas de integración con libmpv y eventos simulados en HSBS, Full SBS, HOU y Full OU. Se seleccionaron submenús desde ambos ojos y se comprobó el cierre con el botón 3D. En ocho capturas las posiciones del submenú coinciden entre ojos y están centradas horizontalmente.
- Pasaron 153 transiciones de calidad durante reproducción. Se comprobaron seis escenarios del ZIP extraído, incluidos PGS, ASS 3D, SRT con audio, SVG y audio sin vídeo, y el selector gráfico con cuatro formatos de entrada.
- Se cotejaron 462 archivos del paquete y 125 módulos del motor. Se conservaron los hashes de los 16 archivos de configuración e historial originales.

## Subtítulos y controles

La prueba adicional de solapamiento detectó que un ASS en Full SBS comenzaba en la línea 829 de 1080 y el panel grande centrado al 68 % llegaba a la 862. Se ajustó el centro al 64 % para terminar en la línea 819. Se repitió la batería y, por separado, la prueba de píxeles con dos tamaños de controles y muestras de SRT, PGS y ASS. Pasaron ambas. Los subtítulos SRT y PGS se mantienen debajo cuando se estima espacio suficiente para dos líneas. Se respeta la posición definida por ASS. No se puede descartar que coincidan con el panel carteles en posiciones arbitrarias, gráficos PGS altos o textos de muchas líneas.

## Incidencias y límites

Antes de incorporar el panel flotante, la prueba de recuperación de un Blu-ray sintético incompleto falló en src/main.rs, línea 2356 de aquella compilación. La petición de captura de vídeo devolvió «error running command» tras detectarse las dimensiones del vídeo. Superó las cinco repeticiones aisladas y la última batería completa. Se desconoce la causa. No se ha demostrado una interrupción de reproducción ni se considera resuelta la intermitencia.

La validación de XR utilizó el renderizado y las coordenadas del reproductor. No se dispuso de gafas Viture físicas para comprobar la experiencia óptica. No se midió el rendimiento sobre todos los equipos ni la latencia óptica.
