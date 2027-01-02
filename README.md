# Enigmax CinePlayer 1.4.1 — Windows 11 x64

La versión 1.4.1 corrige el solapamiento de Recientes con los botones de inicio y reorganiza Información del programa.

## Abrir discos y vídeo espacial

- **DVD-Video sin protección**. Abre la ISO UDF, la carpeta raíz, VIDEO_TS o VIDEO_TS.IFO y elige el menú o la película. En el menú usa el botón DVD, las flechas y Aceptar. Las opciones dependen de la autoría del disco. Para DVD-Audio puedes abrir AUDIO_TS o su IFO. No hay menú de DVD-Audio.
- **Blu-ray**. Para abrir un montaje determinado, selecciona el archivo de BDMV/PLAYLIST sin moverlo de su carpeta. Para reproducir un clip 3D individual, abre su SSIF. Los capítulos y el montaje completo corresponden al disco.
- **MV-HEVC**. Se combinan las vistas de MOV y MP4 cuando el contenedor declara vídeo estéreo y el decodificador identifica ambos ojos. Se usa software para conservar las vistas. No todos los perfiles incluyen esa información.
- **Vídeo 3D → Formato 3D de entrada → 3D · VR180 / 360°**. Prueba los formatos adicionales solo cuando correspondan al material. Se incluyen fotogramas alternos, filas, columnas y damero con el ojo izquierdo primero. Para dos pistas usa Video 1 + Video 2. Para dos archivos sincronizados abre primero el izquierdo y elige L + R para añadir el derecho. Usa material de idénticas dimensiones, cadencia y duración. Estas conversiones requieren CPU adicional y recargan el vídeo. Selecciona Automático para salir.
- Las vistas VR son proyecciones frontales fijas para contenido equirectangular. VR180 usa SBS. 360° admite una imagen o dos en vertical. No hay seguimiento de cabeza.
- **Subtítulos**. Añade desde el selector un TTML o DFXP de texto en UTF-8 con tiempos absolutos o duración en segundos o milisegundos. La adaptación a SRT no conserva la maquetación avanzada. Los subtítulos adaptados usan archivos temporales de sesión. Se amplían los filtros para WebVTT, SAMI, VobSub y otros formatos.

## Audio y vídeo adicionales

- **SACD ISO sin cifrar (experimental)**. Abre la ISO directamente. Se lee la primera área de audio disponible, estéreo o multicanal. Usa Capítulos para elegir canciones si la tabla de tiempos es válida. No se ofrece cambio entre áreas. Se ha probado con imágenes sintéticas, sin verificar discos comerciales ni salida DSD nativa.
- **CD de audio**. Elige Track01.cda u otra pista en la raíz de la unidad óptica. Un archivo CDA copiado al disco duro no contiene el sonido. Se han comprobado pistas con una imagen CUE/BIN. No se ha verificado una unidad física.
- **Vídeo**. Se añaden AVS2 de 8 bits, AVS3, EVC y JPEG XS por software. Mantén la extensión .avs3 en flujos elementales para diferenciarlos de AVS2.
- **Audio**. Se añade Codec2 (.c2). Si una pista APAC de Apple, Dolby AC-4 o MPEG-H 3D Audio tiene una alternativa reproducible como AAC, se prioriza la alternativa en la selección automática. Esta opción no recupera los datos espaciales de la pista original.

No se incluyen descifrado de discos, decodificación nativa de AC-4, MPEG-H 3D Audio o Apple APAC ni la capa de mejora LCEVC.


La barra reúne los tres botones de capítulos, mantiene los saltos de diez segundos y agrupa la inversión de ojos y el paralaje junto a 3D cuando están disponibles. El perfil Gafas XR mantiene los controles y el título centrados. El selector 3D conserva las cinco opciones de reproducción.

La versión 1.3.0 actualiza el decodificador MVC para mejorar la recuperación del par estéreo al saltar de escena. También actualiza la composición de texto y varias bibliotecas auxiliares. Se conservan los perfiles de imagen y los controles.

## Guía rápida

En **Configuración → Presentación de controles → Gafas XR** puedes centrar los controles y menús durante cualquier reproducción. Verás un único panel en 2D, en vistas de un solo ojo y en anaglifo, y uno por ojo en SBS, OU y Frame Packing. El panel flotante ocupa el 55 % del ancho de cada vista y se centra al 78 % de la altura. Con subtítulos ASS/SSA conserva el centro al 64 % para respetar su composición. La ocultación en XR parte de dos segundos con el perfil estándar. Puedes elegir otro tiempo o dejarlo siempre visible. Se conserva la selección al cerrar. Para salir del perfil elige Estándar o TV / VR.

- En Imagen → Zoom, «Llenar pantalla» amplía sin deformar y recorta los bordes. Examina las bandas horizontales y laterales una vez por pulsación, antes del zoom y de la conversión 3D. Si el plano está oscuro, repítelo en una escena luminosa o usa «Zoom manual» (100–200 %). «Original», «Restablecer» y el doble clic en el deslizador recuperan el encuadre. Si el llenado supera el 200 %, el deslizador parte del valor aplicado. Usa Alt con + o − o Ctrl con la rueda para ajustar el zoom, arrastra la imagen ampliada o usa Alt con las flechas para desplazarla y pulsa Alt + Retroceso para restablecer. El zoom se reinicia al abrir otra película. No se aplica a la navegación de menús de disco.
- Pasa el puntero por la línea temporal para ver el capítulo. La rueda sobre Paralaje cambia la convergencia en pasos de 0,1 puntos porcentuales en salidas compatibles.
- En los deslizadores usa la rueda para ajustar y doble clic sobre la barra para restablecer solo ese valor.
- En el selector 3D pulsa el nombre de las gafas para usarlas directamente o la tarjeta de anaglifo para elegir otras.
- En Recientes abre «…» para localizar el archivo, abrir su carpeta o elegir cómo iniciar un vídeo con posición guardada.


Extrae el ZIP completo en una carpeta con permiso de escritura. Abre EnigmaxCinePlayer.exe. El idioma inicial es inglés. En Settings → Language puedes elegir Español. La carpeta config conserva las preferencias y el historial.

### Abrir y continuar

- Pulsa Ctrl+O para abrir un archivo o elige Abrir carpeta Blu-ray / UHD en el menú contextual. El reproductor pregunta si deseas acceder al menú de los discos 2D compatibles. La navegación 3D utiliza reproducción directa MVC. Se necesitan discos previamente desprotegidos.
- En la pantalla inicial, Continuar muestra el progreso cuando hay una posición guardada. En Recientes, pulsa sobre el título para abrirlo, en los puntos para consultar la fecha y localizar un archivo o en la cruz para retirarlo. Limpiar recientes conserva las posiciones guardadas por separado y el último vídeo.
- Activa Navegación → Sesión privada antes de abrir un archivo si quieres evitar que CinePlayer actualice Recientes, el último vídeo o el progreso hasta desactivarla o salir. No borra registros previos, ajustes, marcadores elegidos expresamente ni datos que una aplicación BD-J guarde por su cuenta.

### Ver y navegar

- Haz clic en el vídeo para pausar o continuar. Usa F o doble clic para alternar pantalla completa. El botón derecho abre el menú contextual.
- La barra muestra el tiempo al pasar el cursor sobre la línea. Aleja el puntero hacia arriba mientras arrastras para aumentar la precisión. Al soltar se aplica el salto. En ventanas amplias, pulsa la duración para alternar con el tiempo restante. El tramo azul grisáceo representa la lectura anticipada estimada cuando está disponible.
- Ctrl+G abre el editor de tiempo. Teclea 9000 para 90 minutos o 012436 para 1 h 24 min 36 s. Ctrl+B guarda un marcador. En Marcadores de esta película, el lápiz permite nombrarlo y la cruz eliminarlo. La posición se distingue por título en los discos.
- Navegación → Cola de reproducción admite hasta 100 archivos. Permite selección múltiple, reproducción directa, cambios de orden y listas M3U o M3U8 locales en UTF-8. Abrir una lista añade sus entradas. No se admiten URL ni listas anidadas. El avance automático está desactivado inicialmente.
- En Reproducción → Herramientas se agrupan repetición A-B, avance de fotograma, captura PNG, velocidad, ventana siempre visible y temporizador de pausa. Algunas funciones dependen del contenido o de la salida de audio. El temporizador pausa la reproducción y deja Windows encendido.

### Imagen, sonido y 3D

- Imagen reúne relación de aspecto, HDR, calidad, desentrelazado y perfiles por pantalla. El perfil guarda el tratamiento HDR, el dispositivo de sonido y la salida elegida. No cambia la calibración del monitor.
- Audio muestra el tipo de salida solicitado y, cuando el motor lo confirma, el formato de salida. El idioma preferido se aplica en próximas aperturas sin selección de pista guardada. El reconocimiento regional depende de las etiquetas de las pistas.
- Ctrl+V alterna los subtítulos. En una pista SRT, Aspecto incluye contorno, sombra, fondo, interlineado y margen lateral. La recarga automática se activa expresamente para el SRT externo seleccionado. En ASS se conserva la composición del autor.
- Ctrl+3 permite corregir el formato cuando la detección falla. En el paralaje, la rueda ajusta y el doble clic restablece. La equivalencia en píxeles, si está disponible, se refiere al ancho almacenado por ojo. Ajustes guardados permite guardar y recuperar la calibración de cada modelo de gafas de colores admitido.
- En Configuración → Presentación de controles, TV / VR amplía los botones y el cursor estéreo, deja margen en pantallas amplias y prolonga la visibilidad a cuatro segundos. Estándar restaura tamaño normal, cursor estéreo y ocultación tras 0,45 s. También puedes combinar tamaño y visibilidad. Elegir un tiempo desactiva la visibilidad permanente. Para cambiar atajos, abre Ayuda (F1) → Controles y mando.
- Información de reproducción presenta las métricas disponibles mientras está abierto. Copiar diagnóstico excluye el nombre y la ruta de la película. Detalles técnicos muestra la información de las pistas.

Consulta VERIFICACION_1.4.1.md en el paquete de fuentes para conocer los ensayos y límites de la entrega.

## Acceso rápido al menú del disco

Durante una sesión de navegación Blu-ray 2D/UHD, el botón **BD** de los controles
inferiores y la entrada **Menú del disco** abren el mismo panel: menú principal,
menú emergente, flechas, OK y reproducción directa de la película. Las flechas
mantienen abierto el panel. Escape, Volver, la cruz, un clic fuera o volver a pulsar
BD lo cierran. Al abrir el menú principal/emergente se cierra el panel para dar
el foco al disco. El control de dirección solo se habilita si el motor informa
que hay un menú activo. Cada disco determina qué acciones admite.

El botón se conserva al entrar en la película dentro de la sesión de menús.
No aparece en archivos normales, Blu-ray 3D ni reproducción directa sin menús.
Se reutiliza el motor y no se añade un proceso, sondeo ni renderizador residente.

## Menús Blu-ray y UHD

Al abrir una ISO o carpeta Blu-ray 2D/UHD previamente desprotegida con menú,
se pregunta siempre si abrir el menú original o reproducir la película directamente.
Sin menú se mantiene la reproducción directa. Los discos 3D conservan la ruta MVC
directa y su selector de visualización; no se ofrecen menús Blu-ray 3D.

Se puede arrastrar la carpeta raíz, su carpeta BDMV o abrir BDMV/index.bdmv.
En una sesión con menús, «Menú del disco» ofrece menú principal (Ctrl+M),
menú emergente (Ctrl+P) y reproducción directa. Las flechas, Intro y los clics
navegan por el menú del disco cuando está visible; el clic no pausa el menú.

Java 17 privado y las clases BD-J se incluyen en el paquete. No se instala Java
en Windows ni se necesita para los archivos normales. La sesión de navegación
usa un proceso del propio reproductor: al cambiar a otro archivo termina esa
sesión y se abre una instancia limpia para liberar también la máquina Java.
Los datos persistentes de los discos residen en config/bdj. El disco original
se abre en lectura. No se incorporan componentes de descifrado ni BD-Live como
función verificada. La compatibilidad con aplicaciones BD-J particulares,
contenido secundario y funciones interactivas especiales requiere comprobar
cada disco; no se garantiza la compatibilidad universal.

**Desde 1.0.8:** el actualizador admite este paquete.

**Desde 1.0.7 o anteriores:** extrae manualmente este ZIP
completo junto con tu carpeta config conservada. Los actualizadores antiguos
rechazan las nuevas rutas Java y el mayor número de archivos; 1.0.8 amplía
esa validación para futuras actualizaciones. No copies únicamente el EXE.

### Cómo actualizar desde 1.0.7 o anteriores

1. Cierra CinePlayer.
2. Descarga el **ZIP portátil completo** de 1.4.1 desde la release oficial.
3. Descomprímelo **sobre la carpeta actual del reproductor** y acepta reemplazar
   los archivos del programa. No borres esa carpeta ni su subcarpeta `config`.
4. Ejecuta `EnigmaxCinePlayer.exe` y comprueba la versión **1.4.1**.

El ZIP no contiene `config`, por lo que conserva los ajustes y el historial al
extraerse sobre la carpeta existente. No requiere instalar Java en Windows.
Esta primera actualización es manual; el actualizador de 1.0.8 ya admite el
paquete ampliado para las siguientes versiones.

Los resultados actuales se documentan en VERIFICACION_1.4.1.md. La incorporación de navegación en 1.0.8 se documenta en VERIFICACION_1.0.8.md.

## HDR, sonido y subtítulos

SDR y HDR10 usan gpu-next/D3D11. El modo automático depende del estado HDR de Windows y de la pantalla. También puedes forzar SDR. La ISO UHD facilitada se ha abierto como HEVC 3840×2160 PQ/BT.2020 con D3D11VA y audio TrueHD. Eso no certifica la señal enviada al televisor.

No se garantiza passthrough de metadatos HDR10+ ni salida nativa Dolby Vision, ni reconstrucción FEL verificada físicamente. La interpretación de RPU/reshaping y la reproducción de una capa HDR compatible no equivalen a activar Dolby Vision en la TV. No se ha verificado físicamente una cadena HDR/HDMI.

WASAPI/PCM para altavoces o TV; selección de dispositivo y pistas en el menú. Passthrough opcional AC3/DTS o HDMI ampliado AC3/EAC3/DTS-HD/TrueHD, según receptor y controlador. No se ha comprobado con un receptor físico ni mediante escucha.

SRT y ASS/SSA conservan el renderizado nativo, incluidos estilos y fuentes adjuntas. **Los ASS con eventos estereoscópicos duplicados se detectan y se procesan junto con el vídeo.** Consulta el apartado siguiente. Los subtítulos convencionales se duplican por ojo en las salidas estereoscópicas, sin profundidad añadida. Las pistas PGS del Blu-ray se enumeran y seleccionan con su decodificador nativo; la geometría de PGS se comprueba con patrones sintéticos, sin certificar todos los discos y no se detectan ni transforman PGS estereoscópicos duplicados. Los controles de posición no sustituyen las posiciones explícitas de un ASS.

## Subtítulos ASS 3D

Activado por defecto: **M → Vídeo 3D → Subtítulos 3D → Automático**. Se comparan eventos simultáneos de la pista ASS seleccionada: mismo texto, tiempos, capa y estilo, con posiciones correspondientes en mitades opuestas. Se reconocen posiciones explícitas, movimientos sencillos y márgenes de estilos equivalentes. La identificación queda asociada a esa pista y se reinicia al cambiar de archivo o de subtítulo. No se mezclan dos pistas independientes ni se interpreta como 3D una pista solo por su nombre.

Cuando se confirma una pareja SBS u OU compatible con el formato de vídeo seleccionado:

- Anaglifo: texto y vídeo pasan por la misma matriz de gafas, intercambio de ojos y calibración.
- 2D izquierdo o derecho: se selecciona el mismo ojo para imagen y texto.
- Original: se conservan ambas vistas y su disposición.

Se mantiene la disparidad ya escrita en el ASS; no se inventa una profundidad nueva. La corrección de aspecto utiliza PlayResX/PlayResY: admite, por ejemplo, un ASS Full SBS 3840×1080 sobre vídeo HSBS 1920×1080. No reescribe líneas, estilos, fuentes ni tiempos. El archivo original permanece intacto.

El renderizador fusiona el ASS nativo con el cuadro antes del shader. Para esa pista se utiliza temporalmente la ruta `gpu` de mpv con D3D11; se vuelve a `gpu-next` al elegir un subtítulo 2D o desactivar la función. Se mantiene la decodificación hardware cuando el sistema la admite. La composición anaglifa CPU de compatibilidad se sustituye por GPU mientras haya ASS 3D activo, para que vídeo y texto reciban exactamente la misma transformación; el programa lo indica. En una ISO MVC mostrada por su vista base, un ASS 3D puede requerir decodificar ambas vistas para componerlos juntos.

La detección es conservadora y empieza al aparecer una pareja reconocible, sin recorrer toda la película ni extraer su pista. Para scripts complejos o falsos positivos están **Forzar ASS 3D SBS**, **Forzar ASS 3D OU** y **Subtítulos 2D · no transformar**. Requiere un lienzo ASS explícito válido y un formato de vídeo concordante. Las transformaciones de posición anidadas, pares con contenido/tiempos distintos, algunos recortes complejos y autorías inusuales pueden requerir selección manual. No se garantiza identificar cualquier ASS por análisis semántico. Los subtítulos secundarios simultáneos no forman parte de esta validación.

Pruebas específicas y límites: **VERIFICACION_ASS3D.md**. `verificar-ass3d.ps1` ejecuta 24 casos sintéticos; `verificar.ps1` mantiene la regresión anterior. `build.ps1` también prueba cambios ASS 3D/SRT, búsqueda y conservación de un ASS externo con libmpv real.

## Perfiles y recursos

Puedes guardar opciones como predeterminadas o guardar/cargar manualmente un perfil por archivo. Se almacenan junto a la aplicación en `config/`, con validación de límites y sustitución atómica. El shader temporal de cada proceso se elimina al cerrar. La carpeta portátil debe permitir escritura.

El bucle Rust espera eventos sin sondeo continuo. Búfer nativo de paquetes: 64 MiB delante y 8 MiB detrás. En transporte MVC: 16 MiB delante, sin búfer trasero y 0,25 segundos de anticipación; una reserva de cuadro reutilizada. Estos valores no limitan la memoria total del proceso. Decodificador, referencias de vídeo, GPU, audio y subtítulos necesitan memoria adicional.

En una prueba MVC de 0.2.0 de 20 segundos sobre i9-9900K se observaron 745,7 MiB de memoria privada máxima y cero descartes; no es un máximo garantizado ni una prueba prolongada. El ejecutable usa x86-64 básico y el decodificador selecciona SIMD en ejecución. La compatibilidad y fluidez con todos los Intel desde 2019 no están certificadas.

## Compilación y arquitectura

`build.ps1` compila el puente nativo, comprueba formato, ejecuta clippy con advertencias como errores, pruebas Rust y release. Requiere Rust GNU y MinGW/make/windres; en este equipo están aislados en `work/tools`. Incluye fuentes de edge264-mvc y libudfread y SDK/import libraries del FFmpeg compartido utilizado. Las DLL FFmpeg de `runtime/` se conservan al recompilar. Consulta DEPENDENCIAS.md y licencias/.

`src/lib.rs` y `src/stereo.rs` no dependen de Windows. `player.rs` contiene las políticas de reproducción; `mpv.rs` y `mvc.rs`, enlaces ABI; `windows.rs`, interfaz nativa. El puente C actual depende de Windows. GOOGLETV.md describe el trabajo pendiente para Android: no se entrega APK.

VERIFICACION_ASS3D.md documenta esta ampliación; VERIFICACION.md conserva las pruebas de 0.2.0. No se ha certificado compatibilidad universal. Las fuentes correspondientes del motor y sus dependencias se ofrecen en la misma release: FUENTES.md. Se distribuye como ZIP portátil y se actualiza mediante GitHub Releases; los ejecutables no están firmados digitalmente.

## Actualizaciones desde GitHub

Al abrirse y desde Acerca de > Buscar actualizaciones, consulta la última release estable en un hilo secundario. Solo descarga si aceptas. La actualización utiliza el ZIP portátil completo, verifica hashes, rutas, versión y arquitectura, espera al cierre y sustituye EXE y bibliotecas conservando config/. No ejecuta instaladores ni modifica asociaciones. Ante una sustitución fallida intenta recuperar los archivos anteriores. Consulta ACTUALIZACIONES.md para requisitos, límites y publicación.

`build-portable.ps1` genera un ZIP con los archivos necesarios para ejecutar la aplicación y sus licencias; excluye código, herramientas, pruebas y ajustes personales. El código se mantiene por separado en el repositorio. La preparación de actualizaciones usa almacenamiento temporal, pero las bibliotecas de reproducción permanecen en su carpeta y no se extraen a TEMP para ejecutarlas.

