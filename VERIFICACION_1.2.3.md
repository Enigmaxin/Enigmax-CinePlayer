# Enigmax CinePlayer 1.2.3 · Verificación local en Windows 11 x64

Compilación optimizada con dependencias bloqueadas. Formato y Clippy con advertencias tratadas como errores. 61 pruebas del núcleo y 113 de aplicación aprobadas. Se validaron 153 transiciones de calidad. La batería general excluye 23 pruebas especiales. Se ejecutaron aparte la prueba sintética de bandas y 16 ejecuciones focalizadas que incluyen repeticiones de pruebas y mediciones. Todas finalizaron correctamente.

## Revisión del selector y de la lectura de discos

- 180 transiciones entre modos y gafas en nueve idiomas y nueve tamaños, de 320 × 200 a 1920 × 1080, con ventanas verticales. Se verificaron los rectángulos de los botones y se revisaron las capturas del selector principal a 320 × 200. No hubo intersecciones entre botones ni controles fuera de la ventana.
- Tiempo desde la orden hasta detectar el diálogo visible, en milisegundos. Mediana 55.6, percentil 95 de 68.9 y máximo de 197.5. Se sondeó cada 10 ms. La medición no incluye el retardo físico del monitor.
- Reproducción normal de dos ISO Blu-ray sin cifrado con cuatro saltos por disco, selección de dos pistas de audio y una de subtítulos, y cierre. Una carpeta sintética provoca un error de apertura y comprueba la recuperación por flujo directo, la captura del fotograma y la ausencia de bucles.
- Se reprodujo una infracción de acceso en una prueba con dos consumidores de FFmpeg. Se mantiene una referencia al módulo de libmpv mientras el lector MVC o el detector lo necesitan. En la compilación final se repitió tres veces en procesos independientes el ensayo de cierre del motor con un lector todavía activo. También se ensayaron los ciclos de recursos de Windows y los cambios de calidad MVC.
- ZIP extraído temporalmente y validado con seis pruebas de reproducción y cuatro aperturas del selector 3D.

## Perfil de consumo

Dos pasadas en orden inverso por perfil y entrada. Una ventana de unos cuatro segundos por caso. El indicador gráfico es la suma de las medianas de las últimas 90 muestras disponibles por etapa de renderizado de fotogramas nuevos. La CPU se expresa en segundos de procesador por segundo de reloj. No se midió consumo eléctrico. La memoria es privada del proceso.

| Entrada | Perfil | Indicador gráfico (ms) | CPU (núcleos) | Memoria (MiB) | Pérdidas de salida |
|---|---|---:|---:|---:|---:|
| hdr | Equilibrado · GPU | 1.152 / 1.152 | 0.070 / 0.086 | 491 / 484 | 0 |
| hdr | Mínimo consumo · equipos modestos | 0.588 / 0.588 | 0.133 / 0.020 | 490 / 449 | 0 |
| anaglyph | Equilibrado · GPU | 0.515 / 0.439 | 0.035 / 0.082 | 325 / 317 | 0 |
| anaglyph | Mínimo consumo · equipos modestos | 0.235 / 0.236 | 0.191 / 0.121 | 300 / 293 | 0 |

Frente a Equilibrado, el indicador gráfico bajó alrededor de un 49 % en HDR y entre un 46 y un 54 % en anaglifo. En anaglifo se midió más CPU en las dos pasadas de Mínimo consumo y menos memoria privada. Se conserva el perfil de consumo con escalado bilineal y límites de memoria del demultiplexor. Estos límites no fijan la memoria total del proceso ni garantizan menor CPU en cada escena. Las mediciones no certifican otros equipos ni sustituyen una prueba de larga duración.

## Resolución y zoom

- Muestra HDR10 en el perfil Alto. El decodificador y la entrada del renderizador conservaron 3840 × 2160 en ventanas de 640 × 360 y 1280 × 720. La imagen visible se adapta a los píxeles disponibles y al perfil seleccionado.
- «Llenar pantalla» probado con relación 2,39:1 en ventanas 960 × 540 y 800 × 600. Sin márgenes superior ni inferior. Detección de bandas horizontales integrada probada con patrones sintéticos y rechazo de planos negros o asimétricos.
- Deslizador, cambios en reproducción, cambio de archivo y restablecimiento. Comparación de capturas a 120, 150 y 200 % en varias proyecciones, incluyendo Full SBS, HSBS, Full OU, HOU, SBS anamórfico, anaglifo y Frame Packing. Se verificaron posición en pausa, pistas, ancho decodificado y continuidad del archivo.
- Se comprobó la visibilidad de PGS, SRT y ASS sintéticos en 2D, SBS y anaglifo. También se ensayó ASS 3D con salida anamórfica.
- En una ventana de 960 × 540 se midieron 18 operaciones de llenado con seis combinaciones de entrada y salida. Se comparó el primer llenado, su repetición y el llenado después de un zoom manual del 160 %. El patrón 4:3 dejó un píxel oscuro a la izquierda. La prueba tolera dos píxeles por borde medido y exige menos del 2 % de píxeles oscuros en los patrones luminosos.
- Al arrastrar la muestra ampliada al 150 % se desplazaron ambos ejes sin ordenar pausa. Un clic simple envió una orden de pausa. Se probaron los atajos Alt + suma del teclado numérico, KP9, Ctrl + KP6, E minúscula y Alt + Retroceso. Se verificó el restablecimiento tras modificar directamente el zoom, el desplazamiento, la alineación y el recorte del motor.
- Paquete portátil con 462 archivos verificados. Casos de prueba aprobados en extracción temporal con SVG, PGS 2D y anamórfico, SRT con audio, ASS 3D y solo audio.

## Alcance

La detección de bandas analiza un fotograma al seleccionar la opción. En escenas oscuras, encuadres variables o bandas con gráficos puede ser necesario repetirla o ajustar manualmente. El zoom recorta la imagen sin modificar el archivo. Frame Packing conserva el lienzo 1920 × 2205. Se excluye la navegación interactiva de disco. Las pruebas no certifican otros equipos, pantallas físicas, visores, todos los estilos de subtítulos ni todos los discos.

## Medición de las bandas en la salida

Cada celda indica las filas superiores y columnas izquierdas oscuras en píxeles. La medición usa un punto de muestreo a un cuarto de cada eje.

| Entrada y salida | Primera | Repetición | Tras 160 % |
|---|---|---|---|
| 2D horizontal | 0 / 0 | 0 / 0 | 0 / 0 |
| 2D lateral | 0 / 1 | 0 / 1 | 0 / 1 |
| Full SBS original | 0 / 0 | 0 / 0 | 0 / 0 |
| Full SBS a anamórfico | 0 / 0 | 0 / 0 | 0 / 0 |
| Full OU original | 0 / 0 | 0 / 0 | 0 / 0 |
| Full OU a anamórfico | 0 / 0 | 0 / 0 | 0 / 0 |
