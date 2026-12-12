# CinePlayer 1.2.0 · Interfaz de reproducción
Validación local de la entrega gráfica en Windows x64. Compilación optimizada con dependencias bloqueadas, formato y Clippy con advertencias tratadas como errores.

- core-all — test result: ok. 60 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.27s
- application-all — test result: ok. 102 passed; 0 failed; 22 ignored; 0 measured; 0 filtered out; finished in 356.70s
- core-bar — test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 49 filtered out; finished in 0.05s
- application-bar — test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 111 filtered out; finished in 31.13s

La tanda general (all) se ejecutó antes de quitar una línea decorativa y ajustar los márgenes de la barra. Tras ese retoque visual se repitieron los casos de controles y menús (bar) y las seis comprobaciones del ZIP final.

Prueba nueva de orden de botones y centrado a 1280×720, 1920×1080, 3840×2160 y 2560×1080, con y sin menú de disco. La aplicación comprueba pulsaciones en ambos ojos, menús desplegables, controles de tiempo, volumen, capítulos y título. En ventanas estrechas se usa la distribución compacta. El menú contextual 2D conserva las cascadas nativas de Windows.

Seis casos desde una extracción aislada del ZIP con el manifiesto verificado. SVG, PGS en 2D y anamórfico, SRT con audio, ASS 3D y MP3 sin imagen. Sin certificación en gafas, receptor HDMI o televisor físicos. Las pruebas especiales omitidas por defecto no se incluyen en el recuento de aprobadas. No se ha medido el ahorro de CPU.

SHA-256 del portátil — c839da4fcdc47ae36581b012029a268c52c68f2ec95c2e02634e0df0ee7ff3e8
