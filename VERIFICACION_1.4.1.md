# Enigmax CinePlayer 1.4.1 · Verificación local

## Cambios

Los paneles internos abiertos desde el inicio retiran temporalmente la capa de botones. El cierre solicita un nuevo dibujo al bucle principal, que comprueba si el reproductor sigue en reposo. Recientes se centra y utiliza la altura disponible en esa pantalla. El panel de información destaca el nombre y la versión, agrupa los datos del motor y separa el contacto.

## Resultados

- 76 pruebas del núcleo y 160 de la aplicación superadas. La ejecución ordinaria excluyó 29 pruebas especializadas. Se ejecutaron aparte las tres siguientes.
- Cien ciclos del menú nativo dentro del umbral de recursos GDI.
- Capturas de la ventana real en reposo a 640 × 360, 960 × 540 y 1280 × 720 con una lista temporal de 16 títulos. En cada tamaño se comprobaron las 18 entradas, la ausencia del botón azul de inicio al mostrar Recientes e Información y la igualdad píxel por píxel del inicio antes y después.
- Prueba de información con vídeo OU y perfil XR, contacto accesible y cierre sin cambiar posición ni pausa. Sin validación física con visor.
- Dentro de la batería ordinaria se comprobó la composición de los textos en nueve idiomas y cinco combinaciones de ancho y fuente.
- Cargo fmt, Clippy y compilación optimizada completados. El sistema usó copias para la caché incremental al no poder crear enlaces físicos.

Las comprobaciones de esta revisión se centran en la interfaz. No certifican todas las combinaciones de dispositivos ni sustituyen las pruebas de formatos de 1.4.0.
