# Enigmax CinePlayer 1.1.1 — Windows 11 x64

## Correcciones de 1.1.1

- Configuración reúne solo sus opciones propias y conserva el acceso al selector gráfico.
- Se añade lectura previa acotada al buscar en Blu-ray directo para evitar los saltos posteriores al instante solicitado observados en la ISO de regresión. No afecta al modo de menús ni al transporte MVC.
- La sonda de diagnóstico acepta archivos de solo audio y guarda sus datos reales sin intentar capturar una imagen inexistente.
- Consulta VERIFICACION_1.1.1.md para el alcance y las limitaciones de las pruebas.

## Experiencia de usuario de la entrega 1.1

- Al abrir sin archivo se muestra una pantalla de Abrir, Continuar último vídeo,
  y Recientes. Configuración sigue disponible en el menú principal. El último vídeo ya no se carga antes de elegirlo.
- Navegación reúne recientes, tiempo de destino con controles de horas/minutos/
  segundos, volver al salto anterior, marcadores y una cola sencilla sin miniaturas.
  La cola y su avance automático son de la sesión, desactivados por defecto.
  No se avanza automáticamente desde una sesión de menús Blu-ray.
- Configuración contiene Idioma, Ajustes y su alcance, Controles y mando,
  Presentación de controles y Cambiar modo de visualización. Reproducción,
  imagen/calidad, audio y subtítulos conservan sus menús propios, sin accesos
  repetidos en Configuración. El selector gráfico sigue disponible con
  Cambiar modo de visualización; muestra el formato y modo actual.
- Los paneles visuales indican el alcance del guardado, ofrecen Deshacer el último
  ajuste sin cerrar y Cancelar ajustes para recuperar los valores al abrir el panel.
  Escape/clic fuera cierran conservando los cambios confirmados. Los arrastres no
  confirmados se recuperan. Ctrl+Z deshace el último ajuste visual compatible de la
  misma reproducción; no deshace cambios de archivo, pista ni modo 3D.
- Controles grandes, visibilidad fija o tiempo de ocultación de 450/1000/2000/4000 ms.
  Los cuatro atajos adicionales (recientes, tiempo, deshacer y marcador) pueden
  reasignarse a teclas permitidas. Se conservan Escape y los controles esenciales.
- Durante la preparación en segundo plano se indica la etapa, con Escape para
  cancelar. No se inventan porcentajes. La validación inicial síncrona de una ruta
  o cabecera no se convierte en una operación cancelable por esta función.
- Recuperación de reproducción ofrece reintentar, abrir otro vídeo y, en sesiones
  nativas de disco, reproducción directa. No detecta universalmente un BD-J bloqueado
  ni obliga a terminar un menú estático legítimo.
- Audio/Subs identifica los indicadores declarados de forzados, comentarios,
  audiodescripción y discapacidad auditiva. El botón de información ofrece un
  resumen y acceso a los detalles técnicos existentes; no inventa datos ausentes.
- Recientes y marcadores tienen límites de entradas y tamaño. Los marcadores de
  discos requieren reproducción directa: no se restaura un estado Java BD-J.
  Se respetan las limitaciones conocidas de búsqueda/reanudación ISO.
- Textos nuevos traducidos en los nueve idiomas. No se añaden motores, servicios,
  análisis de imágenes ni miniaturas. El renderizado y el audio mantienen sus rutas.

Se mantiene la pregunta de menú o película en cada apertura de Blu-ray/UHD,
sin recuerdo por disco. No se incorpora descifrado ni menús Blu-ray 3D.
La incidencia de reanudación ISO 123,5 → 125,792 s sigue pendiente; esta entrega
no activa la mitigación experimental ni la presenta como corregida.

La versión técnica 1.1.1 corresponde a la entrega 1.1. Entrega local sin instalador;
no se publica en GitHub hasta recibir una petición expresa.

## Funciones anteriores conservadas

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

### Incidencia conocida de reanudación ISO

En una ISO de prueba, recuperar 123,5 s termina en 125,792 s por el punto de
acceso de vídeo disponible. Se ha localizado y ensayado una mitigación de
lectura previa, pero no está activada en 1.0.9. Véase VERIFICACION_1.0.9.md
incluido en las fuentes; no se presenta esa recuperación como corregida.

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
2. Descarga el **ZIP portátil completo** de 1.0.9 desde la release oficial.
3. Descomprímelo **sobre la carpeta actual del reproductor** y acepta reemplazar
   los archivos del programa. No borres esa carpeta ni su subcarpeta `config`.
4. Ejecuta `EnigmaxCinePlayer.exe` y comprueba la versión **1.0.9**.

El ZIP no contiene `config`, por lo que conserva los ajustes y el historial al
extraerse sobre la carpeta existente. No requiere instalar Java en Windows.
Esta primera actualización es manual; el actualizador de 1.0.8 ya admite el
paquete ampliado para las siguientes versiones.

Los resultados actuales se documentan en VERIFICACION_1.0.9.md. La incorporación de navegación en 1.0.8 se documenta en VERIFICACION_1.0.8.md.

## Cambios de la versión 1.0.7

- La barra reserva temporalmente espacio para subtítulos SRT y PGS convencionales mientras está visible, sin guardar el desplazamiento. Al ocultarse se recupera la posición elegida. Los ASS conservan su composición original.
- Los controles permanecen visibles al situar el puntero sobre ellos o arrastrar un control. Fuera de su zona se ocultan tras unos 450 ms; para mostrarlos de nuevo, acerca el puntero a la barra.

## Validación histórica de 1.0.7

Los resultados y límites de la entrega local 1.0.7 se documentan en `VERIFICACION_1.0.7.md`, incluido en las fuentes. El desplazamiento temporal no reconstruye la cadena de vídeo ni se guarda como preferencia. Los subtítulos ASS mantienen sus posiciones; la ocultación rápida de la barra permite volver a verlos.

## Cambios de la versión 1.0.6

- El título de un MKV se muestra una sola vez cuando el motor concatena dos campos iguales con « / ». Los nombres distintos separados por barras se conservan. La barra de controles y el título de la ventana utilizan el mismo nombre.
- Equilibrado añade antirringing moderado al escalado de imagen y color. Máxima calidad utiliza escalado de color independiente y antirringing en gpu-next. Compatibilidad conserva la ruta de renderizado compatible. Mínimo consumo utiliza escalado bilineal sin antirringing.
- Al cambiar de perfil se restauran todos los parámetros de escalado para evitar ajustes residuales.

## Interfaz

El idioma inicial es inglés. Se puede elegir español, catalán, euskera, gallego, portugués, francés, alemán o italiano en Configuración → Idioma. El selector gráfico de apertura 3D se ajusta a la ventana del reproductor. Los controles de tamaño y posición de subtítulos, brillo por ojo y Crosstalk admiten deslizadores con previsualización. Los valores se guardan al soltar el control.

Cambios y límites de la versión vigente: **[validación de esta entrega](#validación-de-esta-entrega)**. Paralaje en directo, geometría de subtítulos por ojo y navegación ampliada de menús. No se certifican todas las pantallas o receptores.

## Reproducción y subtítulos

- **Opciones → Reproducción:** lectura adaptativa, frecuencia automática opcional, cursor estéreo y desentrelazado automático opcional.
- **Subs → Aspecto de subtítulos:** tamaño entre 50 y 250 % y seis colores para SRT. Restablecer aspecto, al final, recupera tamaño, color y posición para todas las pistas, respetando el contenido escrito en ASS/PGS. ASS/SSA y PGS conservan sus estilos originales; «Posición de subtítulos» ofrece el ajuste vertical del motor, sin forzar posiciones ASS explícitas.
- Los ajustes se guardan atómicamente en `config/playback.json`. Los perfiles explícitamente guardados en `config/screens.json` recuperan salida SDR/automática, dispositivo de audio disponible, PCM/bitstream al cambiar de pantalla. No son una calibración colorimétrica automática ni perfiles ICC generados por el reproductor.
- La lectura adaptativa usa datos comprimidos: reserva orientativa de tres segundos, ampliable a ocho ante espera de caché; máximo 128 MiB, o 32 MiB en mínimo consumo. No aumenta la cola de vídeo sin comprimir MVC. No garantiza resolver saturación o averías del disco. Los saltos MVC dentro del par actual y los cortos hacia delante reutilizan el decodificador, sin otra caché de imágenes.
- **Igualar frecuencia de fotogramas:** desactivada por defecto, actúa en pantalla completa. Prioriza la frecuencia original y después un múltiplo entero exacto: por ejemplo, 25→50 Hz si 25 Hz no está disponible. Verifica la fracción real con CCD y distingue 24 de 23,976 Hz. Conserva resolución y velocidad del vídeo; trabaja en un hilo secundario y restaura el modo anterior. Sin modo compatible o información verificable no fuerza otro. No activa HDMI 3D; un cierre forzado o un fallo del controlador puede impedir la restauración.
- **Posición de subtítulos:** control dentro de Aspecto de subtítulos, con valor visible, −/+ y Restablecer. Aplica sin cerrar el panel. Se oculta para ASS/SSA para conservar su autoría.
- **Clic derecho:** menú nativo en cascada junto al puntero en 2D/anaglifo. SBS/OU y Frame Packing mantienen los menús por ojo, alineados en el plano de la pantalla. Los desplegables de la barra conservan su presentación anterior.
- El cursor integrado se proyecta por ojo en SBS/OU y Frame Packing sobre los controles y menús. Anaglifo y 2D usan el cursor de Windows. La integración física con Virtual Desktop/Quest requiere validación adicional.
- **Audio → Filtros:** Original, Modo nocturno y Claridad de voz. Los efectos son opcionales y se suspenden con bitstream para conservar el flujo original. Se han retirado los ajustes manuales de sincronización de audio y subtítulos, incluidos sus atajos.
- El diagnóstico muestra caché, búsqueda, descartes, A/V y formatos de entrada/salida. Los contadores acumulados no demuestran una causa física. No se añaden miniaturas, análisis visual, servicios residentes ni inferencia IA.

HDR 2D utiliza libplacebo y ST2094-40, con metadatos dinámicos disponibles y alternativa sin ellos. El renderizador compatible usa BT.2390. SDR conserva su tratamiento de origen; no se activa conversión inversa a HDR. La salida real depende de Windows y de la pantalla: no existe una calibración universal para TV, monitores, proyectores y Quest. Véanse las pruebas y excepciones en el informe.

Versión de desarrollo funcional. Se mantiene únicamente la última versión del programa; las versiones obsoletas se eliminan por indicación del usuario. Logo A elegido: cinta dorada y símbolo de reproducción azul.

Corrección MVC incorporada desde 0.2.3: **VERIFICACION_0.2.3.md**. Se reconstruyen las unidades NAL fragmentadas entre paquetes PES del SSIF para evitar corrupción del ojo derecho, comprobada con TALKTOME_3D.iso. Las mejoras de interfaz y la batería previa de sincronización están documentadas en **VERIFICACION_0.2.2.md**.

## Abrir y reproducir

Extrae el ZIP completo y ejecuta `EnigmaxCinePlayer.exe`. Conserva `libmpv-2.dll` y la carpeta `runtime/`. No necesitas instalar Rust ni FFmpeg para utilizarlo. Arrastra un MKV, MP4 o ISO, o pulsa **Ctrl+O**. Para abrir por doble clic, elige el ejecutable mediante «Abrir con» de Windows. Las ISO se leen directamente; no se montan ni se modifican.

La versión aparece en el título, en **Ayuda / F1** y en **Acerca de** dentro del menú general. Se obtiene de Cargo.toml al compilar.

**M / clic derecho:** menú. **Ctrl+3:** vídeo 3D. **Espacio:** pausa. **F / doble clic:** pantalla completa. **Esc:** ventana. **1:** tamaño original, sujeto a los límites de pantalla. **Flechas:** buscar. **Ctrl+S:** subtítulos externos. **Q:** cerrar.

## Presentación estereoscópica

Al abrir cada vídeo reconocido como 3D se pausa temporalmente y se pregunta cómo verlo: **2D sin gafas**, **anaglifo** con las gafas elegidas o **dos vistas originales** para una pantalla 3D. Se pregunta de nuevo al abrir otro archivo o reabrir el mismo; un cambio interno de transporte MVC conserva la elección. Al cerrar la pregunta sin elegir se utiliza 2D izquierdo.

**Vídeo 3D / Ctrl+3** reúne 3D Original, SBS Anamórfico, Anaglifo, 2D y Frame Packing experimental. **Formato 3D de entrada** corrige la detección. El ojo 2D, algoritmo anaglifo, brillo por ojo y crosstalk, y opciones ASS 3D están directamente en Vídeo 3D, sin Avanzado. **Paralaje / Convergencia** se abre desde Vídeo 3D o desde el botón ↔ de los controles; no se duplica en el menú principal. Calidad / consumo permanece en el menú principal, bajo Color / HDR.

El modo automático reconoce etiquetas explícitas del nombre como Full-SBS, HSBS, Full-OU, HOU y MVC, metadatos inequívocos y títulos Blu-ray con vista dependiente. Un nombre genérico «SBS», «3D» o unos metadatos sin información suficiente sobre Full/Half abren primero la confirmación del formato. No se deduce Full/Half por la resolución ni se analiza toda la imagen; un archivo sin etiquetas ni metadatos puede requerir selección manual. Las preferencias de formato y presentación de la película anterior se reinician para evitar aplicarlas al siguiente vídeo 2D. El menú permite corregir el aspecto final de fuentes anamórficas o recortadas.

Los controles inferiores y los menús propios permanecen en el plano de la pantalla, sin desplazamiento de profundidad. En SBS/OU y Frame Packing se proyectan en las mismas coordenadas de cada ojo; en anaglifo no hay separación horizontal entre los canales de color. La misma transformación se aplica a las pulsaciones, al progreso y al volumen. La barra aparece al mover el ratón y se oculta tras la inactividad. Un clic fuera de la barra pausa o reanuda, con una espera breve para distinguir el doble clic, que mantiene pantalla completa. Los botones y el deslizador conservan sus propias acciones. La barra se actualiza como máximo unas diez veces por segundo mientras está visible; la búsqueda con el deslizador se ejecuta al soltarlo.

La composición GPU separa los ojos antes del escalado, trabaja en RGB lineal y no recodifica el archivo. La calibración permite ajustar las ganancias de cada ojo y compensación de fugas hasta 15 %. El nuevo paralaje desplaza ambos ojos en sentidos opuestos, con los subtítulos, sin desplazar la interfaz. Su deslizador aplica al vuelo sin cerrar el panel, admite −2 % a +2 % y Restablecer. Se reinicia a cero al abrir cada archivo y no se guarda. La ruta CPU de anaglifo no compatible conserva el control inactivo sin cambiar el perfil. Los antiguos valores guardados de convergencia/profundidad siguen ignorándose.

**Calidad / consumo:** Equilibrado usa spline36; Máxima calidad, EWA Lanczos; Mínimo consumo, bilineal y menor caché, sin cálculo del pico HDR por píxeles. Se conserva resolución, frecuencia y audio. Compatibilidad utiliza CPU/RGB de 8 bits únicamente para anaglifo; con subtítulos fusionados o calibración se conserva la GPU para mantenerlos. No es un modo de ahorro. La selección se guarda automáticamente en `config/quality.json`, independientemente del resto de ajustes, y se recupera al arrancar. Si no puede guardarse se informa del error y se restablece la selección anterior. La carpeta del programa debe permitir escritura para conservar ajustes. Consulta las mediciones y diferencias de calidad del informe vigente.

Al iniciar sin un archivo indicado, se carga el último vídeo en pausa, con su playlist, posición y pistas guardadas. Bajo el título aparecen **Continuar reproducción** y **Empezar de nuevo**. La reproducción espera esa elección; Espacio o Intro eligen continuar. Si no existe un último archivo disponible, se muestra **Arrastra tu vídeo aquí**. Ctrl+O y arrastrar archivos siguen disponibles. La posición pendiente se conserva durante las recargas MVC.

## Blu-ray e ISO

El menú **Títulos Blu-ray** muestra playlist, duración, número de clips, presencia de SSIF y repeticiones. La selección inicial prioriza un título 3D sin segmentos repetidos; en discos 2D escoge el más largo sin repeticiones. Es una heurística: comprueba el título y elige otro cuando corresponda. No se implementan menús BD-J ni descifrado AACS/BD+.

Para anaglifo o vista dependiente se utiliza un decodificador MVC real. Solo se presenta como MVC cuando se han recuperado ambos ojos. La lectura conserva audio y subtítulos del título seleccionado. El transporte usa una cola pequeña de vídeo sin comprimir; no crea una conversión temporal de la película. Para mostrar la vista base en 2D se evita decodificar la segunda vista y se mantiene la ruta nativa de menor consumo.

El soporte MVC está en desarrollo: las pruebas reales se han realizado con la ISO Hyperspace facilitada. MKV/MP4 MVC, playlists con múltiples clips y cambios de formato necesitan más muestras reales. El transporte actual exige frecuencia constante, dimensiones constantes y YUV 4:2:0 de 8/10 bits. Rechaza discontinuidades que impidan conservar la sincronización. No convierte contenido 2D en 3D.

## HDR, sonido y subtítulos

SDR y HDR10 usan gpu-next/D3D11. El modo automático depende del estado HDR de Windows y de la pantalla. También puedes forzar SDR. La ISO UHD facilitada se ha abierto como HEVC 3840×2160 PQ/BT.2020 con D3D11VA y audio TrueHD. Eso no certifica la señal enviada al televisor.

No se garantiza passthrough de metadatos HDR10+ ni salida nativa Dolby Vision, ni reconstrucción FEL verificada físicamente. La interpretación de RPU/reshaping y la reproducción de una capa HDR compatible no equivalen a activar Dolby Vision en la TV. No se ha verificado físicamente una cadena HDR/HDMI.

WASAPI/PCM para altavoces o TV; selección de dispositivo y pistas en el menú. Passthrough opcional AC3/DTS o HDMI ampliado AC3/EAC3/DTS-HD/TrueHD, según receptor y controlador. No se ha comprobado con un receptor físico ni mediante escucha.

SRT y ASS/SSA conservan el renderizado nativo, incluidos estilos y fuentes adjuntas. **Nuevo: los ASS con eventos estereoscópicos duplicados se detectan y se procesan junto con el vídeo.** Consulta el apartado siguiente. Los subtítulos convencionales se duplican por ojo en las salidas estereoscópicas, sin profundidad añadida. Las pistas PGS del Blu-ray se enumeran y seleccionan con su decodificador nativo; la geometría de PGS se comprueba con patrones sintéticos, sin certificar todos los discos y no se detectan ni transforman PGS estereoscópicos duplicados. Los controles de posición no sustituyen las posiciones explícitas de un ASS.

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

## Cambios de 0.2.7

Distribución y actualización del conjunto portátil, recuperación ante archivos bloqueados y validación estricta del ZIP. La ventana de descarga atiende eventos durante la conexión y lectura de red. Se descarta una posición de reanudación pendiente al abrir otro archivo; los errores de presentación y ASS se registran sin diálogos que bloqueen el consumidor de eventos. La aplicación puede continuar si falla la asignación del icono. Auditoría y límites: VERIFICACION_0.2.7.md.

## Cambios de 0.2.5

En el menú Acerca de se puede buscar actualizaciones manualmente; la consulta sigue ejecutándose en segundo plano e informa del resultado. La barra inferior incluye Audio y Subs (A/S en ventanas pequeñas), con las pistas disponibles y desactivación de subtítulos. Las búsquedas, cambios de pista y controles de reproducción se envían de forma asíncrona. Las búsquedas rápidas se agrupan con una solicitud activa y una pendiente; se descartan al cambiar de archivo o cerrar. Los errores de controles se muestran sin diálogo modal y se conserva un diagnóstico acotado en config/ultimo-error-reproduccion.log. Consulta VERIFICACION_0.2.5.md para el alcance de las pruebas.

## Cambios de 0.2.8

Motor reconstruido desde revisiones fijadas de mpv y FFmpeg; ambos comparten las bibliotecas FFmpeg. Carga de dependencias desde runtime/ mediante directorios DLL explícitos, sin buscar en PATH o el directorio de trabajo. Inventario, licencias y paquetes de fuentes correspondientes incluidos. Verificación: VERIFICACION_0.2.8.md.

## Cambios de 0.2.9

El selector inicial de vídeo 3D usa botones grandes accesibles de Windows. Ofrece 2D izquierdo, anaglifo con cinco gafas, Full SBS 3840×1080 y Full SBS anamórfico 3840×2160. Los dos últimos componen dos vistas de 1920×1080 o 1920×2160 en la GPU: expanden HSBS y convierten OU/MVC a SBS. El modo anamórfico estira la altura y se verá deformado antes de activar SBS en la pantalla 3D. No crea ni convierte archivos en disco ni cambia la resolución HDMI de Windows. En un monitor de otra resolución, la composición se adapta al área de reproducción.

Cada shader tiene una ruta inmutable por contenido durante la sesión. Así se evita que la caché de mpv mantenga las gafas, la inversión o el shader anaglifo anterior al elegir 2D. Las variantes iguales reutilizan el mismo archivo y la carpeta de sesión se limpia al cerrar.

La aplicación recuerda la posición en config/resume.json y pregunta al reabrir el mismo medio si se quiere reanudar o empezar desde cero. Incluye el título MPLS de las ISO. Solo conserva posiciones a partir de 10 segundos y a más de 10 segundos del final; un vídeo terminado deja de ofrecer reanudación. La identidad combina ruta, tamaño y fecha de modificación para evitar aplicar posiciones a otro archivo sustituido. Máximo 500 registros y un límite de tamaño; escritura atómica. Se actualiza en memoria cada 5 segundos y en disco cada 30 segundos, además del cierre y cambio de archivo. Un cierre forzado puede perder hasta el último intervalo de guardado; el cierre nativo puede recuperar la última muestra de 5 segundos si mpv ya ha finalizado.

Verificación y límites: VERIFICACION_0.2.9.md.

## Cambios de 0.2.10

El EXE declara PerMonitorV2 desde su manifiesto, antes de crear ventanas. La pantalla completa utiliza el área completa del monitor que gestiona mpv, sin modo exclusivo ni cambios de resolución de Windows. Se comprobó a 3840×2160 con escalado del 150 %, tanto con gpu-next como con gpu. Las barras que correspondan a la relación de aspecto de la película se conservan.

La barra inferior añade «⋯», con el resto de opciones del menú contextual. Usa el mismo constructor y las mismas acciones, omitiendo las secciones de pistas y 3D, que tienen botones propios. Conserva salida de audio, dispositivo, aspecto, HDR, ayuda, información y actualizaciones.

Se explicita el fallback de mpv: métodos acelerados seguros, variantes con copia y, si no funcionan, decodificación software; tres errores de decodificación consecutivos disparan el siguiente método. El renderizador intenta gpu-next y después gpu, y Direct3D puede recurrir a WARP si no logra crear el dispositivo físico. Los hilos software se ajustan a los procesadores lógicos, con máximo 8 para FFmpeg y 4 para MVC. No se reducen la resolución ni la precisión del vídeo para ocultar una falta de rendimiento. Estos límites contienen la memoria por fotogramas y evitan cuatro trabajadores MVC en equipos con uno o dos procesadores lógicos; no garantizan menor consumo o más velocidad en cualquier equipo.

MVC conserva el decodificador software de ambas vistas. Los filtros CPU de compatibilidad y la conversión HDR para anaglifo conservan auto-copy: pueden decodificar por hardware, pero el procesamiento de esos filtros sigue en CPU. La composición normal y las salidas Full SBS usan GPU. Información de reproducción incluye el modo activo y el diagnóstico de ventana/monitor. Ver VERIFICACION_0.2.10.md para resultados y límites.

## Cambios de 0.2.11

El selector inicial prioriza el formato original HSBS/HOU, identificado por su nombre y con instrucciones para activar SBS o arriba/abajo en una pantalla compatible. Esta salida conserva el empaquetado y no crea las texturas intermedias de resolución fija. El escalado final del monitor sigue siendo necesario cuando su resolución difiere. 2D izquierdo y anaglifo permanecen disponibles; Full SBS 3840×1080 y SBS anamórfico 3840×2160 se presentan como alternativas de compatibilidad, con advertencias sobre interpolación y posible reducción de detalle de fuentes mayores. Para Full SBS/OU completos, la pantalla y su configuración de salida deben admitir ese empaquetado.

Las barras de volumen y progreso utilizan la misma proyección que el resto de controles. Se desactiva la barra 2D de mpv; rueda, teclas de volumen y búsquedas por teclado muestran el panel proyectado. El volumen también aparece en ventanas más pequeñas cuando queda espacio. El arrastre SBS conserva el ojo donde comenzó, no salta al cruzar la división y utiliza la coordenada final al soltar, incluso fuera del panel o cuando no llegó el último evento de movimiento. Shift+flechas izquierda/derecha permite búsquedas exactas de un segundo.

Una ISO puede conservar archivos AACS aunque su vídeo ya esté legible. Si libbluray rechaza abrirla, se intenta una única lectura UDF alternativa del mismo título, limitada a títulos 2D de un clip. Antes de admitirla se exige decodificar una imagen válida por software; después mpv usa su decodificación habitual, incluida la aceleración compatible. No se descifra contenido, no se modifica ni extrae la película y no se sustituye silenciosamente el título seleccionado. Esta vía conserva los flujos de audio y subtítulos del M2TS, admite búsquedas y limita el final al intervalo del título. No reconstruye capítulos MPLS ni menús; los títulos de varios clips siguen necesitando la vía Blu-ray habitual.

Ver resultados y límites en VERIFICACION_0.2.11.md. La versión no está publicada en GitHub y no se crea instalador.

## Cambios de 0.2.12

Vídeo 3D y la pregunta inicial incluyen Frame Packing 1920×2205 (composición). Produce en GPU dos vistas 1920×1080, una encima de otra, separadas por 45 líneas negras. Conserva la proporción de cada ojo mediante bandas cuando sea necesario, permite intercambiarlos y transforma también el ASS 3D fusionado. Es una composición de imagen, no una activación de Frame Packing HDMI: no cambia la resolución/frecuencia de Windows ni negocia el modo 3D del televisor. Si la ventana tiene otra proporción, el lienzo completo se ajusta a ella sin recortarse. HSBS/HOU originales siguen siendo las opciones recomendadas para pantallas compatibles con esos formatos.

Los controles se proyectan dentro de cada vista Frame Packing y excluyen el hueco y los márgenes laterales de las zonas de pulsación. También funciona el arrastre de progreso y volumen en cada ojo. El perfil conserva esta salida como delivery=3, sin cambiar los valores anteriores.

Al cambiar el volumen aparece durante aproximadamente 1,8 segundos un aviso con porcentaje y flecha de subida/bajada; silencio y reactivación tienen su propio mensaje. El aviso sigue el modo 2D, anaglifo, SBS, OU o Frame Packing. Reutiliza el panel y su temporizador, manteniendo el límite de unas diez actualizaciones por segundo y sin sondeo cuando está oculto. Se incorporan más datos de diagnóstico a petición en Información de reproducción: decodificador activo, renderizador, FPS y retrasos de presentación.

No se incorporan miniaturas, inferencia IA, decodificadores adicionales ni colas nuevas. Frame Packing utiliza un paso de composición GPU solo al seleccionarlo; puede requerir más memoria gráfica que el original sin composición. No se afirma consumo idéntico o mínimo universal. Pruebas y límites en VERIFICACION_0.2.12.md.

## Cambios de 0.2.16

Selector J con cinco tarjetas e iconos de acción directa, fotografías fijas embebidas y aspecto de cristal sobre una ilustración suavizada. Original y 2D no tienen descripción. Las gafas tienen selector visual y Volver. No se captura el escritorio ni la película, ni se añade un motor web o animaciones. Los recursos gráficos se liberan al cerrar la ventana.

Se retira Full SBS 3840×1080 y se migra su perfil a Original. Los modos conservan las muestras de origen; el anamórfico se ajusta a 16:9 al presentar, sin lienzo fijo 4K, y OU se reorganiza en SBS sin cambiar la cantidad de píxeles. Frame Packing conserva 1920×2205 por excepción expresa del usuario. La pantalla completa usa el visualizador, sin modificar sus temporizaciones.

Capítulo anterior, lista y capítulo siguiente están en la barra. En ventanas muy estrechas se mantiene la lista. Los títulos MVC importan capítulos de su fuente original. Ver VERIFICACION_0.2.17.md para pruebas, límites y coste de los modos.

## Interfaz M y auditoría de 0.2.16

Barra flotante con progreso verde suave, controles de capítulos/volumen y menús oscuros. Audio y Subtítulos muestran los datos de cada pista en dos líneas; Subtítulos incluye añadir pistas y ajustar la apariencia de SRT. Cerrar y Volver tienen mayor contraste. Se conserva el procesamiento del vídeo y la política de aceleración automática. Resultados y límites de audio, HDR, MVC y recursos: **VERIFICACION_0.2.17.md**.

Durante la reproducción, los menús de Audio, Subtítulos, 3D, Opciones, capítulos y sus submenús se componen dentro del vídeo en cada ojo. Una segunda pulsación de 3D cierra su desplegable; también admiten Escape, teclado y rueda. Se recuperan −10 y +10. La selección inicial mantiene las tarjetas visuales; durante la salida estéreo se emplean desplegables sobre la imagen para que ambas vistas reciban la interfaz. Los selectores de archivos de Windows y los diálogos del actualizador siguen siendo ventanas del sistema en 2D.

## Cambios de 0.2.17

Se eliminan los menús, el botón y los ajustes de convergencia del vídeo y profundidad añadida de subtítulos. Los perfiles antiguos ignoran esos dos valores, conservando el resto de preferencias y la disparidad escrita en los ASS 3D. El botón de formato se llama «Formato 3D». Controles y menús permanecen en el plano de pantalla. «Continuar último vídeo» recupera la ruta, playlist y posición de las ISO, conservando la búsqueda pendiente durante las recargas MVC. Pruebas y límites: VERIFICACION_0.2.17.md.

## Cambios de 0.2.18

Se recuerda el último vídeo al confirmar sus pistas, sin esperar necesariamente a la primera imagen. Las escrituras tardías de otras instancias no sustituyen una apertura más reciente y el historial se combina bajo bloqueo. Se guardan las pistas de audio y subtítulos por archivo, incluidos subtítulos desactivados y SRT/ASS externos. Las elecciones se restauran también al recargar el transporte. El actualizador usa un manifiesto público con SHA-256, conserva una caché de 12 horas para consultas automáticas y respeta las esperas del servidor también al consultar manualmente. Ver VERIFICACION_0.2.18.md.

## Cambios de 0.2.19

Calidad / consumo está en el menú principal, inmediatamente debajo de Color / HDR. Los tres perfiles existentes conservan sus índices y ajustes. Se añade Mínimo consumo · equipos modestos: escalado bilineal, análisis de pico HDR desactivado y límites de búfer de hasta 16 MiB delante y cero detrás (8 MiB delante en MVC). No cambia la resolución, los FPS, la salida 3D ni la selección de audio. Conserva la aceleración automática y el tone mapping. El escalado es más suave y el HDR depende más de los metadatos; el menor búfer trasero puede requerir volver a leer al retroceder. No equivale a un límite de memoria total ni garantiza fluidez en cualquier ordenador.

Al salir del perfil se restauran los límites reales anteriores del transporte. El botón 3D conserva su selector y ofrece Todas las opciones 3D; la etiqueta SBS se muestra como Reproducir en SBS Anamórfico. Audio y Subs muestran idioma y códec/formato de cada pista con nombres legibles; los datos ausentes no se inventan. El menú contextual y los cuatro accesos de la barra comparten sus constructores y acciones.

## Cambios de 0.2.20

La elección de calidad se guarda automáticamente. Los perfiles GPU cambian sin reconstruir innecesariamente el filtro; la alternativa CPU de anaglifo recibe las superficies aceleradas mediante una conversión explícita y conserva GPU cuando lo requieren subtítulos o calibración. Mediciones de recursos, transiciones y límites: VERIFICACION_0.2.20.md.

## Cambios de 0.2.21

La preparación pesada se ejecuta en un trabajador acotado y conserva el archivo actual ante fallos. El puente transmite las etiquetas principales de color y SAR; permite subtítulos incrustados aunque no haya audio. Los menús se invalidan al cambiar de archivo y el actualizador solicita el cierre normal. Pruebas y limitaciones: VERIFICACION_0.2.21.md.

## Historial de la entrega 1.0.2

Consulta VERIFICACION_1.0.2.md en el paquete de fuentes para cambios, pruebas, mediciones y límites; el informe no se incluye en el ZIP portátil.

Los ajustes de subtítulos y brillo usan paneles compactos con valores actuales visibles, botones −/+ y restablecimiento por parámetro. Los colores se eligen mediante su nombre y una única marca de selección. No es necesario entrar en listas de porcentajes. Los paneles conservan la columna y el anclaje de los menús anteriores; no se trasladan al centro. Cada pulsación aplica y guarda un cambio, sin arrastre continuo ni escrituras por fotograma. Escape, clic fuera y Subs conservan el cierre habitual. El tamaño y color siguen limitados a SRT; ASS/PGS conservan su autoría. La calibración por ojo sigue siendo de anaglifo. La versión permanece en 1.0.2.

56 pruebas del núcleo, 58 de aplicación y la prueba aislada de recursos GDI aprobadas; 153 transiciones de calidad, 45 selecciones de brillo y 45 de aspecto, cinco proyecciones y 65 posiciones. Los sondeos de fluidez aislados no registraron pérdidas en los cinco escenarios cortos medidos. No equivale a una certificación universal ni resuelve por sí mismo el fallo histórico intermitente de metadatos gamma.

No se modifican las DLL ni se atribuye una mejora general de CPU o calidad a la comparación inicial con MPC. Se conserva la caché predeterminada tras medir el intercambio entre RAM y CPU. Las configuraciones e historiales originales se restauran y los paquetes se comprueban antes de retirar los obsoletos. No se publica automáticamente ni se genera instalador.

Al cambiar de ojo o pasar a 2D durante una reproducción MVC activa se conserva el mismo flujo, sin reabrir la ISO. Abrir directamente en 2D sigue usando la vista base AVC y su aceleración disponible. Mantener MVC durante un cambio conserva la continuidad, pero no reduce su coste de decodificación al de AVC.

Accesos únicos a los paneles: **Pista de subtítulos → Aspecto de subtítulos…** y **Vídeo 3D → Avanzado → Ajuste de brillo por ojo y crosstalk…**. Abren directamente el panel completo; los restablecimientos se encuentran dentro de él. Se conserva la ubicación de los accesos, la proyección por ojo y el guardado automático.

La posición de subtítulos se oculta para ASS/SSA, sin explicación adicional en el panel. SRT y PGS conservan el control de posición y su restablecimiento; los botones se reactivan al cambiar a esas pistas. Los colores de SRT se muestran por nombre y marca de selección, sin muestras ni repetición del nombre elegido en la cabecera. Versión mantenida: 1.0.2.

Los paneles de aspecto y calibración incluyen «Volver» en la cabecera. Aspecto regresa a Pista de subtítulos; calibración regresa a Avanzado. También se puede volver con Retroceso o Alt+Izquierda. Escape, la cruz y clic fuera cierran el panel. Los ajustes aplicados y guardados se conservan al volver y reabrir; se mantienen las entradas únicas, la ubicación y la versión 1.0.2.


## Validación de la versión 1.0.3

Consulta VERIFICACION_1.0.3.md para resultados y límites. Los patrones sintéticos permiten detectar deformación
en PGS, SRT, ASS convencional y ASS 3D; no certifican todos los subtítulos existentes. Frame Packing sigue siendo
una composición 1920×2205 y no activa HDMI 3D. Los subtítulos convencionales de esa salida se dibujan tras
la composición, evitando rasterizarlos primero en la baja resolución de una fuente HOU. Los ASS 3D conservan
la fusión previa y la posición de sus eventos por ojo. Volver es más grande en las cabeceras gráficas y en
los submenús nativos en cascada. La única DLL del motor modificada es libmpv, con sus fuentes y parche incluidos.

La selección 2D de un ojo de una fuente empaquetada usa un shader GPU, conservando las muestras del ojo elegido. Evita los cambios dinámicos de recorte del renderizador que se observaron junto a paradas en las pruebas. Añade un paso GPU sencillo; no equivale a coste cero. La cadena de filtros solo se modifica cuando cambia su contenido.
