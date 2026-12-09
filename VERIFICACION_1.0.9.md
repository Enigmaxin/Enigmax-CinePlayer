# Enigmax CinePlayer 1.0.9: acceso rápido a la navegación de discos

Entrega local del 9 de diciembre de 2026. No publicada en esta tarea.

## Cambios

El botón BD y la entrada Menú del disco abren el mismo panel, únicamente en
sesiones de navegación Blu-ray 2D/UHD. El botón permanece durante la película
dentro de esa sesión y no se añade a archivos normales, Blu-ray 3D ni discos
abiertos directamente sin menús. El panel ofrece menú principal/emergente,
flechas, OK y reproducción directa. Las direcciones se habilitan cuando el
motor informa de un menú activo. Las operaciones permitidas dependen del disco.

Las flechas mantienen abierto el panel. Escape, Volver, la cruz, un clic fuera
y la segunda pulsación de BD lo cierran. Abrir otro menú o la reproducción
directa cierra primero el panel. El estado del disco se recibe mediante los
observadores existentes, sin añadir sondeo ni otro motor/proceso de reproducción.

Se corrigió un conflicto de entrada entre la sección interna discnav de libmpv
y los controles: en sesiones del disco, Lua dirige las entradas al panel o al
disco según el foco. El estado se lee como valor nativo y se conserva en dos
indicadores locales; fuera de estas sesiones no se añaden consultas síncronas
en los movimientos del ratón. El panel reutiliza los overlays existentes.

## Verificaciones ejecutadas

- Formato, Clippy con advertencias como errores y compilación release: aprobados.
  Cargo y recursos PE del ejecutable indican 1.0.9.
- Batería general secuencial: 80 pruebas de aplicación y 58 del núcleo
  aprobadas, cero fallos. Las 20 pruebas especiales omitidas de esa ejecución
  no se cuentan como aprobadas.
- Seis comprobaciones focalizadas aprobadas: distribución del botón en ocho
  anchuras/cinco alturas, región de clic, ausencia fuera de navegación nativa,
  cierre antes de cambiar de sesión y panel real en las dos ISO HDMV indicadas
  por el usuario. Cada filtro seleccionó una prueba.
- El mismo panel también se comprobó en una ISO UHD BD-J con el Java privado,
  incluidas direcciones y los métodos de cierre.
- Las dos ISO HDMV también pasaron tandas de diez ciclos: cuarenta aperturas/cierres
  de panel en total, más el cierre al volver a pulsar BD en cada sesión.
  Se mantuvieron URI, generación de transporte y filtros de vídeo. El reloj
  avanzó unos cinco segundos por tanda, sin descartes de salida/decodificador
  en esas mediciones, realizadas sin capturas ni logging intensivo.
- Se comprobaron por entrada real del motor Escape, clic fuera y pulsación del
  botón de apertura. Las capturas diagnósticas se realizaron en una tanda
  separada para no atribuir su coste de codificación PNG al reproductor.
- La batería general incluye pistas y filtros de audio, SRT/ASS/PGS, cambios
  de modo, color, cadencia y controles estéreo. No certifica todos los equipos,
  discos, receptores o la cadena de transmisión a Quest/Virtual Desktop.

Los ensayos iniciales detectaron el conflicto con Escape; se corrigió y se
repitieron las tandas. También se adaptó la confirmación del controlador de
pruebas para acciones de navegación que no cambian el texto del panel. Esa
confirmación solo existe al compilar pruebas y no se incluye en el EXE normal.

## Diagnóstico de reanudación ISO: incidencia todavía pendiente

La recuperación de 123,5 s que terminaba en 125,792344 s se reproduce también
con libmpv directamente, sin historial ni interfaz de CinePlayer, tanto con
decodificación por hardware como por software. Esperar al arranque completo
antes del salto no lo evita.

Se inspeccionó en lectura el acceso de libbluray y la secuencia entregada:

- La marca de entrada del clip es 11,692688889 s.
- Al solicitar 123,5 s, libbluray informa de un acceso a 122,786955556 s.
  El primer paquete de vídeo entregado no está marcado como fotograma clave.
- El primer fotograma decodificable aparece con PTS 137,485033 s. Restando la
  entrada del clip, corresponde a 125,792344 s: el valor observado en el fallo.
- Al pedir lectura desde 122,5 s, sí se obtiene un fotograma clave anterior
  al destino. Con hr-seek-demuxer-offset=1 en el ensayo, el motor entrega
  123,498389 s, dentro del fotograma correspondiente a 123,5 s.

Por tanto, el fallo se ha localizado en el punto de acceso y la disponibilidad
de fotogramas decodificables en esa ruta Blu-ray, no en la persistencia del
historial ni en la GPU. No se ha demostrado si el origen último es cómo se ha creado o indexado ese contenido o un comportamiento de libbluray con ese
índice. No demuestra una avería del disco físico ni una ISO dañada.

La documentación de la revisión fijada de mpv describe precisamente la opción
hr-seek-demuxer-offset para este tipo de limitación. Leer antes añade trabajo
durante los saltos, sin cambiar la velocidad o el contenido de la película.
La mitigación se ha ensayado de manera aislada, pero NO está activada en esta
entrega. Sigue pendiente de corrección y validación en las demás rutas.
No se presenta el fallo de reanudación como corregido en esta entrega.

## Conservación y entrega

Se mantiene una base de código y no se crea instalador ni publicación GitHub.
No se actualizan las bibliotecas del motor ni Java. Los originales se abren
en lectura; los extractos breves del diagnóstico se eliminaron tras analizarlos.
Las rutas privadas, registros completos y comprobaciones de conservación se
guardan en work/validacion-1.0.9, fuera de los paquetes públicos.

Las verificaciones finales del ZIP y del ejecutable empaquetado se registran
en esa carpeta. No se afirma una ausencia absoluta de defectos ni un mínimo
universal de consumo.
