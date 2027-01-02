# Enigmax CinePlayer 1.4.0 · Verificación para Windows x64

El ZIP portátil contiene 479 archivos comprobados contra el manifiesto y la carpeta de distribución. SHA-256 del ZIP

`fe7e86000b8696677da7aa845de8cc0f8ae95f185f3a683703e09feb973bad67`

## Validación de la entrega

- Formato Rust, Clippy y compilación optimizada completados. El sistema de archivos recurrió a copias en la caché incremental.
- Pasaron 76 pruebas del núcleo y 160 de la aplicación. La ejecución ordinaria omitió 27 pruebas especializadas. Se ejecutó por separado la de 100 ciclos del menú nativo, con 0 objetos GDI antes y 1 después, dentro del umbral de 2.
- Pruebas de ajuste y rasterización de «Acerca de» en nueve idiomas y cinco combinaciones de ancho y fuente. Prueba adicional en una ventana de vídeo OU con perfil XR, contacto visible, cierre y conservación de pausa y posición. La simulación XR no sustituye una prueba con gafas físicas.
- Perfil de pantalla con receptor ausente y bitstream HDMI solicitado. Se comprobó el retorno a la salida automática sin exclusividad ni bitstream. El resultado depende del receptor y del controlador al utilizar equipo real.
- Se comprobó que la instantánea del menú conserva los signos & y los submenús. Las correcciones del diálogo minimizado y de Intro en Volver requieren confirmación manual en otras configuraciones de escritorio.

## Cobertura acumulada durante 1.4

Se probaron DVD PAL sin protección con capítulos y audio AC-3, acceso a listas MPLS, clips SSIF, secuencias mixtas de tramos planos y estereoscópicos y muestras de MV-HEVC. En listas mixtas sintéticas se compararon 504 cuadros y 35 saltos. Los ensayos anteriores a la compilación final no garantizan la navegación de todos los discos, perfiles de vídeo espacial o configuraciones de hardware. Las listas MPLS requieren sus clips originales. Una copia incompleta puede impedir la detección de tramos 3D. DVD-Audio no incluye navegación por menús.

Para las fuentes de terceros consulta FUENTES.md y el manifiesto de dependencias de esta publicación.
