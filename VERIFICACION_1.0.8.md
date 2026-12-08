# Enigmax CinePlayer 1.0.8: navegación Blu-ray 2D/UHD

Entrega local del 8 de diciembre de 2026. No publicada en esta tarea.

## Alcance e implementación

- ISO y carpetas completas previamente desprotegidas. Se pregunta al abrir un
  disco con menú si usar la navegación original o reproducir la película.
- Las entradas carpeta raíz, BDMV e index.bdmv se normalizan a una sola raíz.
  Los discos identificados como 3D conservan la ruta directa/MVC anterior.
- Se utiliza la navegación existente de libmpv/libbluray, con Java 17 privado
  para BD-J. No se recompilan ni sustituyen las DLL del motor. No se instala
  Java globalmente ni se introduce un segundo decodificador/renderizador.
- Una sesión de navegación pertenece a un proceso del propio EXE. Al salir
  del disco se termina esa sesión para liberar también la VM. Los argumentos
  se pasan sin shell y las variables privadas se restauran al abrir otra sesión.
- Durante la navegación, el disco controla sus pistas y secuencias; no se le
  aplica un salto del historial de reproducción directa. Se ofrecen acceso al
  menú principal, menú emergente y salida hacia la reproducción directa.
- La inspección es asíncrona y no crea una VM. Los descriptores del índice
  permiten identificar un menú BD-J aunque Java no esté cargado. La ABI leída
  se limita expresamente a libbluray 1.5 y se contrastó con sus cabeceras C.
- Los JAR se construyeron desde libbluray 1.5.0. Se corrigió la construcción de
  URI de archivos, que fallaba con # en la ruta temporal. Se verificó la misma
  ISO UHD antes y después, incluidas rutas con espacios, # y caracteres no ASCII.

## Resultados registrados

- Formato Rust, Clippy con advertencias como errores y compilación release:
  aprobados. Versión de Cargo y recursos PE: 1.0.8.
- Batería general secuencial: 57 pruebas de biblioteca y 75 de aplicación
  aprobadas, sin fallos; 17 especiales omitidas en esa ejecución general.
- Tras los últimos ajustes de inspección: cinco pruebas unitarias específicas
  aprobadas. Las pruebas especiales se ejecutaron después de forma independiente.
- Navegación real: 13 casos aprobados, seleccionando una prueba en cada ejecución:
  tres ISO (dos HDMV y una UHD BD-J), tres accesos al disco UHD montado en lectura
  (raíz/BDMV/index.bdmv) y siete carpetas reales HDMV/BD-J. Se verificaron menú
  interactivo, comandos de navegación, continuidad del transporte bd://menu,
  exclusión del historial directo y terminación del proceso de prueba.
- El motor informó D3D11/P010 y BT.2020/PQ en la muestra UHD. La prueba nativa
  permitió pasar del menú a la película. Esto no es una medición colorimétrica
  de una TV HDR ni demuestra soporte de todos los perfiles Dolby Vision.
- 50 inspecciones seguidas: handles 994 → 994 después de estabilizar la
  inicialización del motor; ningún módulo JVM retenido. Las mediciones iniciales
  coincidían con apertura asíncrona de claves de asociaciones de Windows y no
  permitían atribuir sus variaciones a los discos. Se conservan esos registros.
- Actualizador: 35 comprobaciones de validación/recuperación aprobadas con
  PowerShell 7 y otras 35 con Windows PowerShell 5.1. La prueba 5.1 ejecutó el
  código integrado en memoria, sin cambiar la política de ejecución de Windows.
- ZIP portátil: 462 archivos de contenido, hashes y versión PE verificados.
  Cuatro pruebas desde una extracción aislada aprobadas: PGS 2D, PGS anamórfico,
  SRT con audio y ASS 3D original. Se comprobó la ausencia de errores Lua al
  arrancar una reproducción de prueba.
- Comprobación visual: diálogo de elección y entrada al menú UHD desde el EXE
  empaquetado, acceso al menú principal y cierre de la sesión. La navegación
  automatizada por comandos cubrió más casos que la comprobación visual.

## Incidencias y límites

Una carpeta parcial conserva los índices/listas de un disco, pero solo cuatro
vídeos de extras; falta el clip de arranque del menú. El motor devuelve error
de lectura y no puede abrir ese menú. Se conserva como caso negativo: no se
reconstruyen ni modifican los archivos originales. Las otras 13 estructuras
completas de la tanda final aprobaron.

Un ensayo HDMV inicial arrancaba involuntariamente en pausa por reutilizar la
configuración de capturas; el menú no podía aparecer tras su introducción. Se
corrigió el arranque del ensayo y se repitió. No se atribuye ese fallo al uso
normal del reproductor. Las pruebas de uniones NTFS precisaron el contexto
normal de Windows; la ejecución restringida no permitía crearlas.

La compatibilidad no es universal: BD-Live, vídeo/audio secundarios, discos
cifrados y menús Blu-ray 3D no están verificados en esta entrega. Las pruebas
no cubren todas las GPU, televisores ni controladores. La VM y las aplicaciones
de cada disco consumen memoria adicional; no se afirma un mínimo absoluto ni
ausencia total de defectos. No hay una comparación estadística de consumo con
otros reproductores para esta funcionalidad.

La primera actualización desde 1.0.7 o anteriores requiere extraer el ZIP
completo manualmente sobre la carpeta existente, conservando config. El
actualizador antiguo no admite las rutas Java ni más de 256 archivos. Desde
1.0.8 se admiten esas rutas con hashes y hasta 512 archivos. Instrucciones
detalladas en INSTALACION.txt, README.md y ACTUALIZACIONES.md.

Los registros completos y rutas privadas de las muestras permanecen en
work/validacion-1.0.8, fuera de los paquetes públicos. Las películas, ISO,
subtítulos originales y la configuración previa del usuario se conservan.
