# Operación Tostadora | Plan de ejecución y relevo

Este archivo es la bitácora de trabajo. Leer primero el apartado de relevo y el TODO. Actualizar ambos al terminar cada lote y antes de interrumpir. Las casillas marcadas describen trabajo comprobado. Una alternativa estudiada y descartada debe quedar identificada como tal, con el motivo. Una prueba pendiente o fallida nunca cuenta como aprobada.

## Relevo

- Punto de partida del 27 de diciembre de 2026, rama `steady-streaming-and-player-layouts`, commit `21d6c68`. El único cambio inicial era la eliminación de `plan.md`. El usuario pidió expresamente crear aquí este plan nuevo.
- Línea base completada y publicada al usuario antes de cambiar la producción. Consultar la bitácora para el estado actual.
- El último cambio de producción es 476781f. Los resultados verificados están al final, en las secciones Cierre y Segunda sesión. Las próximas investigaciones están separadas del trabajo completado. No volver a aplicar la caché, la paginación o la selección de adaptadores.
- Entorno disponible. Windows, PowerShell, Rust y Cargo 1.98.1, edición 2024, winit 0.30, wgpu 29.0.4 según Cargo.lock, Python 3.14 con Pillow y NumPy. El sistema enumera Intel UHD Graphics 31.0.101.4146 y NVIDIA GeForce RTX 3050 6GB Laptop GPU 32.0.16.2147. Comprobar cuál elige wgpu en cada serie.
- Al retomar, ejecutar `git status --short -uall`, `git log -12 --oneline` y leer el final de este archivo. Revisar cambios parciales antes de ejecutar generadores. Los resultados locales viven en `target` y pueden faltar en otra máquina. Conservar las referencias originales. Si faltan, usar `python tools/glass/prepare.py original` para regenerar las fuentes de 21d6c68 en la copia de laboratorio y repetir después en el mismo equipo, con las mismas fuentes, versión del controlador, adaptador y escala.
- No usar git push. No consultar ni modificar bases de datos. No incluir emojis ni comentarios en el código. Mantener al margen cambios ajenos. Ninguna publicación externa. No cambiar características, disposición, audio, red, preferencias, interfaz de línea de comandos ni valores predeterminados. No añadir modos de baja calidad. Conservar el comportamiento de todos los ajustes, muelles, velocidad de reproducción visual, límites de FPS y efectos ópticos.

## TODO verificable

- [x] 0.1 Inspeccionar el árbol de trabajo, Rust, adaptadores y versión efectiva de wgpu.
- [x] 0.2 Leer gpu.rs, glass.wgsl, scene.wgsl, text.rs, bootstrap.rs, spring.rs y el ciclo de renderizado y eventos en main.rs.
- [x] 0.3 Ejecutar tests y Clippy de origen. 60 pruebas aprobadas y 5 ignoradas. Clippy se detiene en dos funciones de ui.rs con 8 argumentos. Ver `target/glass-baseline-test.log` y `target/glass-baseline-clippy.log`.
- [x] 0.4 Preparar y compilar la copia instrumentada de escritorio para reposo. El script inicial está en `tools/glass/prepare.py`.
- [x] 0.5 Contar draws y presents en reposo visible, minimizado y oculto. Registrar duración y distinguir el arranque de cada intervalo.
- [x] 0.6 Crear casos deterministas, instrumentar pases, guardar PNG, tiempos, recuentos y memoria.
- [x] 0.7 Verificar la repetibilidad del original. Publicar tabla inicial antes de optimizar.
- [x] 1.1 Comprobar las causas de redraw. Conservar Wait y los plazos útiles. Corregir solo despertares con evidencia.
- [x] 1.2 Medir caché de base, blur y vidrio escalado. Probar invalidaciones.
- [x] 1.3 Evaluar regiones sucias en composición final con progreso animado. Conservar solo si compensa la memoria y el tiempo de copia.
- [x] 2.1 Medir cuánto queda de blur y composición al cambiar realmente el fondo. Evaluar recortes con margen conservador.
- [x] 2.2 Evaluar interior plano y AA. Mantener todas las muestras donde cambien el resultado.
- [x] 2.3 Evaluar el muestreo en scene.wgsl, las letras desenfocadas, el trabajo redundante y los pases que puedan eliminarse.
- [x] 3.1 Medir memoria útil, eliminar destinos innecesarios y comparar máximos por escena.
- [x] 3.2 Evaluar atlas físicos de hasta 2048 por página, crecimiento bajo demanda, reutilización e invalidación.
- [x] 4.1 Negociar límites reales y rutas de respaldo. Verificar compilación GL en Windows, selección automática y software.
- [x] 4.2 Pruebas de DX12, Vulkan, GL, WARP, escalas 50, 75 y 100, AA Off, X4 y X16, pérdida simulada de superficie y restauración. Los límites de cobertura se detallan al final.
- [x] 5.1 Verificar todos los cambios por separado, registrar commits y evidencia. Resolver o aislar fallos preexistentes de Clippy sin modificar funciones de producto.
- [x] 5.2 Entregar comparación por escena, desviación máxima por canal, cobertura, memoria, equipo y brechas.

## Fase 0 | Línea base y protocolo

### Mapa del código de origen

1. `crates/yt-reflect-ui/src/gpu.rs` contiene GraphicsInstance, GraphicsTarget y Renderer. Windows elige DX12 por defecto y respeta WGPU_BACKEND. El manifiesto Windows compila Vulkan y DX12. El adaptador se pide con LowPower, superficie compatible y force_fallback_adapter desactivado. Se parte de downlevel_defaults ajustado a la resolución y se pide max_non_sampler_bindings de 4096. Verificar qué límites hacen falta realmente.
2. Renderer::draw sube la miniatura suavizada, configura o recupera la superficie, escribe viewport y óptica, aplica el filtro separable del fondo si cambió, reúne quads y genera tres rangos ordenados. Primero va el contenido de base, luego las sombras, por último los elementos superpuestos. La base se limpia y se vuelve a dibujar. Si hay vidrio o blur de borde corren tres reducciones y dos ampliaciones. Se reutilizan los destinos de mitad y cuarto. No contar cinco texturas.
3. La escala de vidrio original es 75 por ciento, regulable de 50 a 100. El vidrio directo usa resolución completa para áreas de hasta 20 000 píxeles físicos o escala 100. El grande se procesa en una textura escalada y luego se compone. Ya existen scissors por panel. El último pase dibuja la base, los efectos de borde, las sombras, cada panel en orden y el overlay. Los tiempos de un pase agregado no separan sus draws.
4. `glass.wgsl` usa coordenadas del píxel físico para el grano, sin reloj ni generador externo. La normal viene de cuatro SDF. Hay AA por cobertura y sobremuestreo óptico en el bisel. Dentro todavía pueden actuar profundidad, aberración, tinte, especular y grano. El kernel Kawase emplea nueve muestras por destino. El desenfoque gaussiano del fondo ya tiene dos ejes y marca de suciedad.
5. `scene.wgsl` reúne iconos SDF, texto, imágenes, sombras, barras y fondo. Examinar los accesos a texturas previos a elegir el tipo. El blur real de glifo depende de sigma, con radio ceil(2.5 × sigma), muestras bilineales agrupadas y límites suaves por glifo. No asumir un kernel constante de 5 por 5. Las miniaturas de respaldo pueden hacer 81 muestras.
6. `text.rs` cachea glifos por carácter, tamaño y peso. R8Unorm ya existe. Las UV se normalizan a 4096 y el shader corrige el alto físico. El atlas empieza en 4096 × 256 y crece por potencias de dos. Las miniaturas comienzan en 1 × 1 y pasan a filas de 16 celdas de 256, con área útil de 254, hasta 256 entradas LRU. Considerar el efecto del aspecto del atlas en sigma.
7. `bootstrap.rs` dibuja el arranque mediante softbuffer. No mide el vidrio final. `spring.rs` integra en subpasos con dt acotado. No cambiar umbrales, coeficientes, oleaje, vinilo ni splash.
8. `apps/yt-reflect-desktop/src/main.rs` ya mantiene dirty y usa Wait o WaitUntil según plazos. Revisar render, redraw, hide_window, resumed, user_event, window_event y about_to_wait. El ocultamiento libera gráficos. Distinguir bombeo de audio, diagnósticos, reintentos, cargas de imágenes, animaciones y fotogramas de fondo de una presentación efectiva. La app de producción con --window-smoke fuerza actividad y sale en la primera presentación. No usar ese comportamiento para medir reposo.

### Cómo medir sin contaminar la aplicación

1. Generar una copia en `target/glass-lab` solo con manifests, fuentes, assets y dependencias locales. Instrumentar esa copia. Usar el Cargo.lock original y la misma carpeta de dependencias compiladas. No introducir flags de producto ni requerir TIMESTAMP_QUERY en producción. Mantener los scripts de laboratorio separados de la aplicación.
2. Para el instrumento de escritorio, desde la raíz en PowerShell ejecutar las órdenes siguientes. Repetir la preparación después de modificar código. No sobrescribir el binario de la aplicación normal al hacer las mediciones finales.

```powershell
python tools/glass/prepare.py idle
cargo build --manifest-path target/glass-lab/Cargo.toml --target-dir target --bin glass-idle
target/debug/glass-idle.exe --window-smoke
```

3. Usar el arranque efímero sin feeds. Solo en la copia desactivar el bucle forzado y la salida inmediata del smoke. Programar límites de observación a 3, 6, 9 y 12 s. Confirmar que el renderer existe al empezar el reposo. Contar llamadas a draw y present efectivas después de estabilizar. Registrar también si hay entrada o cambios del sistema. Una ventana minimizada y una oculta deben tener cero presentaciones. Si el muestreo modifica el resultado, explicar el sesgo y repetir.
4. Para GPU, crear una ventana invisible para seleccionar formato y adaptador. Usar el mismo Renderer, compose_ui, dimensiones físicas, escala, pipelines, shaders, orden de capas y mezcla. Renderizar a una textura copiable del mismo formato. No contar la copia a CPU ni la espera del compositor como tiempo de GPU. Imprimir modelo, backend, formato, dimensiones y escala. Si hay timestamp queries, registrar inicio y fin de cada pase y usar el período de la cola. Medir también el intervalo de GPU entre el primer inicio y el último fin. Si faltan consultas, identificar qué tiempos son de CPU y qué sincronización incluyen.
5. Crear datos locales idénticos de portada, miniaturas, tarjetas, pistas, letra temporizada y niveles. Fijar tiempo de animación, fase y posición para capturas, terminar la transición de portada y conservar el grano por coordenada. En rendimiento hacer avanzar la posición de reproducción y la fase con pasos deterministas. No cronometrar exclusivamente el mismo frame inmóvil. Separar el primer frame, calentamiento y mediciones en régimen estable. Registrar mediana y p95, número de muestras y draws. Repetir si se solapan resultados por variación térmica o energía.
6. Cubrir Home, Radio, Library, Explore, Search, Artist, Album, Playlist, Browse, cada LibrarySection, Settings con sus ocho pestañas y NowPlaying en Song, Video y Lyrics con Squared, ReflectModern, ReflectGlass, ReflectPulse, AppleMusic, AppleMusicV2, Hero, Vinyl y Compact. El vídeo embebido externo queda fuera del framebuffer de wgpu. Añadir muestras con fondo personalizado, actualización de sus píxeles sin cambio de tamaño y cambios de escala o AA. Distinguir los datos sintéticos de una sesión real.
7. Guardar PNG RGBA sin pérdidas. Convertir BGRA solo al exportar. Comparar todas las imágenes por nombre, dimensiones y cuatro canales en enteros con signo. Calcular máximo absoluto por canal, píxeles fuera de tolerancia y peor caso. Exigir conjuntos completos y error de hasta 2 inclusive. Una media pequeña no salva un píxel fuera del límite. Verificar que la repetición del original sea estable.
8. Registrar dimensiones y bytes por textura viva única. Multiplicar por cuatro para RGBA8 y por uno para R8. Separar recursos transitorios, destinos compartidos, buffers, swapchain y textura de lectura. Consultar el informe de asignación del dispositivo si está disponible. No confundir bytes lógicos, reserva del driver, RAM del proceso o VRAM física residente. Calcular reducción con el mismo conjunto de imágenes en ambos extremos.
9. Parar antes del primer cambio de producción y comunicar la línea base, incluso si algún apartado tiene una limitación comprobada. Mantener intactos los PNG y registros originales.

## Fase 1 | Evitar trabajo repetido

1. Contrastar las mediciones con la condición update y los eventos que llaman a redraw. Si el reposo ya da cero no reescribir el scheduler. Mantener el manejo de exposiciones, redimensionado, foco y recuperación. No detener llamadas necesarias para el audio o el temporizador de vídeo. Probar ocultar, restaurar, minimizar y reanudar.
2. Antes de volver a pintar la base, comparar su descripción de renderizado real. Preferir comparación exacta de quads ya convertidos a coordenadas físicas y color de limpieza frente a hashes con colisiones. Mantener el procesamiento necesario para el atlas, hits, LRU, imágenes faltantes y animación de portada. Vigilar el coste en CPU de copias y comparaciones. Si se omite una subida parcial del buffer, respetar los offsets y los cambios de longitud.
3. Invalidar cuando cambie cualquier entrada que afecte al resultado. Incluir tamaño, escala, nueva superficie o dispositivo, cambios de recursos usados, filtros, uploads sobre la misma textura, reciclaje de celdas y glifos. Un fotograma decodificado del fondo debe invalidar su contenido aunque mantenga las dimensiones. No invalidar el fondo por mero avance del reloj.
4. Cachear el resultado final de blur por contenido de base y radio efectivo tap. Distinguir entre blur no solicitado y resultado válido. Si cambió la base cuando no había paneles, el próximo vidrio debe generar su blur. La salida escalada depende además de la lista ordenada de ópticas, recortes y escala. La luz, opacidad, cromatismo, AA, profundidad y controles laterales cuentan. Nunca reutilizar una textura recién creada hasta escribirla.
5. Para zonas sucias probar una imagen persistente de composición si la superficie admite COPY_DST. Las imágenes de swapchain alternan y pueden perder contenido. No cargar directamente los píxeles de la presentación anterior desde ellas. Acotar el daño con la unión de límites anteriores y actuales, incluir las extensiones de blur y sombras, redondear hacia fuera, intersectar con cada scissor, mantener el orden y reponer también el fondo bajo los elementos que desaparecen. Si cambia el orden o no se demuestra la dependencia, repintar de forma conservadora. Medir la memoria de la imagen adicional y el coste de copiar a superficie. Si perjudica la meta de memoria, explorar reutilizar destinos existentes sin conflictos de lectura y escritura.
6. Probar secuencias con y sin cristal, barra en avance y retroceso, cambio de longitud del texto del reloj, cambio de carátula, scroll, overlay emergente, vídeo de fondo y vuelta a una escena anterior. Comparar cada transición contra renderizado completo. Evitar que la caché esconda un frame atrasado.

## Fase 2 | Píxeles y shaders

1. Usar los tiempos residuales para ordenar experimentos. Para recortar blur partir de los rectángulos visibles de paneles y edge_blurs. Expandir por desplazamiento máximo de lente, magnificación y dispersión, desplazamiento de muestras AA, filtrado bilineal y clamp. Propagar demanda desde la salida hacia atrás en cada nivel con relación exacta de tamaños, tap de bajada y 0.7 × tap de subida. Incluir los vecinos de las esquinas y redondeos de niveles impares. Si el conjunto ocupa toda la ventana o aumenta mucho los draws, conservar el pase completo. Si se cachea un área parcial, invalidar al ampliar o mover la demanda.
2. Calcular qué puede omitirse cuando t vale 1 y slope vale 0. Conservar el desplazamiento por profundidad, los tres canales cuando diverjan y el término especular incluso en la zona plana. La normal puede intervenir en la línea de borde más allá del bisel. Evitar ramas que vuelvan indefinidas las derivadas. Mantener la misma posición de grano y cuantización en cada destino.
3. Para AA comparar la cobertura SDF existente con el trabajo óptico por muestra. No sustituir el muestreo de una imagen variable por cobertura geométrica sin comprobar los bordes con patrones de alto contraste. Probar ajustes 1, 4 y 16 cuando estén disponibles. Descartar cualquier atajo que falle una captura o anule un ajuste.
4. Llevar lecturas de textura al tipo de elemento que las consume, comprobar si el compilador ya lo hacía y medir. Buscar overdraw sin mover capas semitransparentes. No fusionar pases que introduzcan realimentación de textura, eliminen cuantizaciones intermedias o cambien la mezcla sRGB.
5. Para letras, medir el coste de las líneas desenfocadas frente a las activas. Aprovechar que los quads de glifo están redondeados a píxeles. Evaluar reutilizar máscaras por glifo, fuente, radio exacto, escala, límites y generación de atlas. Como alternativa evaluar dos ejes manteniendo pesos, bordes y precisión. Evitar cachés ilimitadas por valores continuos durante una animación. Conservar el resaltado parcial de palabra y las opacidades. Comparar transiciones entre líneas, caracteres de reserva y tamaños extremos.

## Fase 3 | Memoria

1. Construir inventario de destinos por estado. A escala 100 o sin panel grande no se necesita color escalado. Sin vidrio ni blur de borde no se necesita pirámide. Crear al primer uso, invalidar al cambiar tamaños y evitar reservar simultáneamente dos generaciones en régimen estable. Medir también el coste de asignar y liberar repetidamente durante animaciones.
2. Mantener la capacidad de 256 miniaturas, su resolución útil y la política LRU. Evaluar páginas independientes de hasta 8 × 8 celdas, con crecimiento en filas según demanda. Evitar reservar las cuatro páginas desde el inicio. Mantener un espacio UV lógico estable cuando haga falta para no alterar la relación entre sigma horizontal y vertical. Conservar márgenes de un texel. Evitar arrays de bindings que exijan extensiones opcionales.
3. Mantener R8 para glifos. Usar el mismo sistema de coordenadas lógicas o traducir bounds y clips de forma exacta. Comprobar expansión, sustitución y salto a otra página antes de que quads ya emitidos lean memoria reciclada. Evitar cambiar el orden de los elementos al agrupar por página. Probar los índices frontera 0, 7, 8, 63, 64, 127, 128, 255 y reemplazo 256. Medir con pocos recursos, ocupación intermedia y atlas lleno.
4. Reportar la memoria mínima que exigen los datos conservados. Por ejemplo, 256 imágenes RGBA de 254 × 254 requieren 66 064 384 bytes útiles sin compresión, incluso antes de sus márgenes. No prometer un ahorro fijo por paginación de un atlas lleno. Cuantificar el resultado con el inventario real sin extrapolarlo a toda la VRAM.

## Fase 4 | Compatibilidad

1. Revisar el manifiesto de la UI y las implementaciones de wgpu instaladas. Compilar GLES en Windows. Mantener la elección inicial preferida y el override explícito del entorno. Si el backend principal no presenta o no crea dispositivo, evaluar el siguiente compatible y por último software disponible. No convertir el arranque con softbuffer en una supuesta prueba de Liquid Glass.
2. Seleccionar adaptadores compatibles con la superficie. Validar límites para texturas, atributos, uniformes dinámicos, offsets alineados, grupos, samplers y formatos de color. No solicitar features de telemetría al binario final. Comprobar que una resolución o recurso fuera de límites no provoque un panic. No reducir resolución como remedio silencioso. Preservar la creación de superficie en el hilo apropiado.
3. Verificar DX12, Vulkan, GL y, si están instalados, WARP o llvmpipe. Registrar identidad y tipo real del adaptador. Probar tanto el inicio como una escena completa. Separar compilación de una ruta, creación de dispositivo y ejecución real. No inferir compatibilidad con una iGPU antigua a partir de una GPU moderna. Si falta un runtime o controlador, registrar el error concreto y dejar la prueba pendiente.
4. Comprobar que el respaldo automático se active ante fallo real o inducido dentro del laboratorio, sin cambiar la CLI. Comparar imágenes dentro del mismo backend. Reportar por separado diferencias entre controladores.

## Reglas de aceptación, commits y entrega

- Hacer un cambio lógico por commit local. Incluir en el mismo lote las pruebas específicas y la actualización del TODO. No mezclar una optimización de shader con un cambio de caché o de selección del dispositivo. Usar git add con rutas concretas y revisar git diff --cached. No incorporar binarios, PNG masivos ni logs al historial.
- Medir el candidato antes de conservarlo y tras cada commit repetir capturas, benchmark, `cargo test --workspace` y `cargo clippy --workspace --all-targets -- -D warnings`. Guardar salida y código de retorno por separado. Si Clippy descubre más fallos anteriores al desbloquear los dos conocidos, registrarlos. No ocultar advertencias mediante excepciones globales.
- Comparar con la referencia inicial y con el último cambio aceptado. Si la diferencia supera 2/255 en cualquier canal o no hay mejora reproducible en el objetivo medido, deshacer solo el experimento propio. No resetear el árbol de trabajo. Para compatibilidad la evidencia de mejora es ejecutar una ruta antes inaccesible. Dejar registro de ensayos rechazados.
- Para cada escena calcular factor como mediana inicial dividida por mediana final. Informar p95 y número de draws. La reducción de memoria es 100 × (1 − bytes finales / bytes iniciales). Comparar con las metas de 5× y 50 por ciento. Si un pase intacto ya cuesta más de una quinta parte del frame de referencia, cuantificar por qué eliminar solo los otros pases no alcanza. Una limitación de un experimento no constituye prueba general de imposibilidad.
- Al finalizar, comprobar el estado del repositorio y que no queden procesos del instrumento. Entregar links al plan, registros y capturas. Enumerar configuración, hardware, escala, tiempos, máximo por canal, frames de reposo, ramas no probadas y resultados fallidos. No inventar cifras ni marcar un objetivo pendiente como cumplido.

## Bitácora de ejecución

| Etapa | Resultado | Evidencia |
|---|---|---|
| Inspección inicial | Base 21d6c68 leída. Sin cambios de renderizado | Archivos indicados en el mapa |
| Pruebas iniciales | 60 aprobadas y 5 ignoradas | target/glass-baseline-test.log |
| Clippy inicial | Falla too_many_arguments en compose_output_device_picker y compose_settings_discord | target/glass-baseline-clippy.log |
| Instrumento de reposo | Cero draws y presents en 3 s por estado visible, minimizado y oculto | target/idle-before.log |
| Referencia | 55 casos, dos capturas por caso, repetición con error máximo 0 RGBA | target/glass/base y target/glass/repeat |

### Reproducción del laboratorio GPU en Windows

Ejecutar desde la raíz con un nombre de corrida nuevo. Se necesita Python con numpy y Pillow. No ejecutar prepare.py idle mientras se compila el laboratorio GPU. En el modo de vídeo la propia UI fuerza Squared independientemente del layout guardado. La prueba cambia la posición y las fases a 60 Hz simulados. El caso de fondo alterna dos imágenes de 512 × 512 cada frame. No se miden decodificación ni presentación del escritorio.

```powershell
python tools/glass/prepare.py
cargo rustc --manifest-path target/glass-lab/Cargo.toml --target-dir target --bin yt-reflect-ui -p yt-reflect-ui -- -C link-arg=/STACK:16777216
python tools/glass/run.py candidato
python tools/glass/report.py target/glass/base target/glass/candidato
python tools/glass/compare.py base candidato
```

El instrumento usa el perfil dev y 16 MiB de pila para el ejecutable de medición. Se usa el mismo perfil en ambas series. Tiempo de GPU desde el primer inicio al último fin de pase. Datos crudos en frames.csv, inventario y adaptador en resources.log. Si falta TIMESTAMP_QUERY se registra tiempo CPU hasta la espera del dispositivo. La copia de capturas ocurre fuera de las consultas. Cada serie principal tiene 10 frames de calentamiento y 35 medidos. Cada PNG conserva el primer y el último estado en archivos separados.

| Escena | Mediana inicial µs | p95 µs | Draws | Base µs | Vidrio escalado µs | Final µs |
|---|---:|---:|---:|---:|---:|---:|
| Home | 1035,05 | 1180,11 | 24 | 204,84 | 253,96 | 336,46 |
| Song-Squared | 1113,96 | 1154,74 | 23 | 265,73 | 0 | 601,41 |
| Lyrics-Squared | 2096,67 | 2147,99 | 12 | 262,24 | 0 | 1583,96 |
| Settings-LiquidGlass | 1036,09 | 1066,62 | 26 | 138,38 | 254,48 | 402,66 |
| Wallpaper-75 | 1856,25 | 1934,44 | 26 | 623,85 | 255,42 | 340,88 |

Intel UHD DX12, 1280 × 820, DPI 1, BGRA8 sRGB, 52,083332 ns por tick. Base de 26,281 MiB en texturas propias de las cuatro escenas principales. Atlas de miniaturas 16 MiB, portada 2,25 MiB, glifos 1 MiB, base 4 198 400 bytes, vidrio escalado 2 361 600, pirámide 776 160, logo 36 864 y dos texturas vacías de 4 bytes. El fondo añade 3 MiB. Informe del asignador al final con instrumentación de 39 387 136 bytes asignados y 75 628 544 reservados. No se midió residencia física.

### Cambios y verificaciones posteriores

- 6ea3975 verificado. 110 imágenes idénticas, tests aprobados y mismos dos errores de Clippy. Evidencia en target/glass/6ea3975 y target/6ea3975-*.log.
- 1.2 en validación. Se compara la base ya transformada, se conserva la pirámide por tap y se compara la óptica del vidrio escalado con sus recortes. Las sustituciones de imagen, el reciclaje de glifos y los cambios de fondo invalidan la base. Ver corrida cache.
- 3ddaf66, corrida cache. Home 348,44 µs, Song 640,05, Lyrics 1625,83 y Settings 417,92. Error máximo 0, tests correctos, mismos dos errores anteriores de Clippy. Para regenerar la referencia de 21d6c68 usar herramientas del commit 6ea3975.
- 1.3 en validación. Cuando la base se estabiliza se guarda la composición en el formato de salida y se presenta con un pase de pantalla completa. Se repinta todo si cambian ópticas, recortes o cantidad de quads. El inventario cuenta el máximo entre primer y último frame. Ver corrida damage.
- Primer ensayo de damage rechazado. Error máximo 53 en 929 píxeles por clasificar el vidrio según el recorte sucio. Se corrigió usando siempre el área original del panel para elegir el pipeline. Validar damage2 antes de continuar.
- c834bed, corrida damage2. 110 imágenes idénticas. Home 164,53 µs, Song 160,10, Lyrics 160,83 y Settings 165,21. Cinco draws en régimen estable. 30,285 MiB con composición persistente, 4,004 MiB más que la base. Tests correctos y dos fallos ya conocidos de Clippy.
- Fase 2. Se descartó sustituir las muestras por cobertura SDF sola. Home-0 de la corrida analytic se desvía hasta 115/255 en verde. Se conserva AA completo. El ensayo lens evitó calcular normales fuera de bisel y borde manteniendo la magnificación y los tres canales. Con fondo cambiante bajó de 1865,88 a 1805,26 µs, con 110 PNG idénticos. Validación del commit en lens-final.
- bd60abe, corrida lens-final. Fondo cambiante 1797,50 µs. 110 PNG idénticos y tests aprobados. Clippy sigue fallando en los dos sitios iniciales.
- 2.3 Las letras ya se reutilizan en la composición fuera del daño, con 11,15 µs para actualizar la región de progreso en Lyrics. Se conserva el kernel original al desplazar las líneas. En el ensayo sample se condicionaron las lecturas de texturas al tipo de quad. El pase base del fondo cambiante bajó de 627,71 a 573,18 µs sin diferencias en 110 PNG. Validar la combinación con la mejora de normales en sample-final.
- 9635f4d, corrida sample-final. 110 imágenes idénticas y tests correctos. Fondo cambiante 1768,38 µs. Se conservan los dos hallazgos iniciales de Clippy.
- 2.1 Se descartó el prototipo de franjas. La envolvente de vidrio ocupa toda la ventana en las cuatro escenas, y Song y Lyrics tienen blur a pantalla completa. Recortar la última ampliación en ocho franjas dio 1763,96 µs con fondo cambiante, solo 0,25 % menos y dentro del ruido. Se mantienen recortes por panel y caché de la pirámide. Evidencia en rects y bands. El recuento de draws de bands no incluye los draws experimentales inyectados a posteriori.
- 3.2 Miniaturas paginadas en capas de cuatro celdas de 256, glifos R8 en páginas de hasta 2048 × 2048. Las UV virtuales mantienen el sigma original. Primer ensayo pages descartado por seleccionar el primer bloque en imágenes sin blur. Se corrigió el origen de clip para Image y se agregó una prueba de los 256 índices. Ver pages2.
- 8432c53, corrida pages2. Máximo RGBA 1,1,1,0 en 110 imágenes. Pruebas correctas y Clippy como al inicio. Miniaturas de 16 a 11 MiB. Glifos de 1 a 0,125 o 0,25 MiB. El fondo cambia cada frame y tarda 1816,67 µs, una regresión de 48,29 µs frente a sample-final que se registra a cambio de la reducción de memoria.
- 3.1 Validar en scaled la asignación condicional del destino escalado. Si solo se necesita vidrio directo se libera la textura y se invalida su contenido. Al volver al vidrio escalado se crea la textura antes de dibujar.
- 5ee6f59, corrida scaled. Liquid Glass directo libera 2 361 600 bytes en Song y Lyrics, con 22,283 MiB de texturas propias frente a 26,281 originales. Error máximo 1/255, 63 pruebas aprobadas y 5 ignoradas. Se conservó la pirámide compartida porque todas las escenas medidas la usan. No se implementó su liberación cuando no hay efecto alguno. El 50 % supondría un límite de 13,141 MiB. En esta carga hay 41 imágenes de 254 × 254 RGBA, una portada de 768 × 768 y una base de 1280 × 820. Solo esos datos suman 16,34 MiB sin márgenes ni compresión. Es un límite de este diseño con todos esos recursos residentes.
- Fase 4. Activado gles en Windows. Selección por adaptadores compatibles, GPU antes que CPU, DX12 antes de Vulkan y GL, integrada primero en cada backend. Se usa downlevel_webgl2_defaults con resolución y alineación del dispositivo. Se continúan probando adaptadores tras errores de solicitud de dispositivo o validación de pipelines. GL necesita dos capas mínimas para vistas de array en esta versión del HAL. La instrumentación admite GLASS_QUICK=1 para cinco escenas de tres frames y GLASS_TEST_CPU=1 para excluir las GPU en el laboratorio. Estas variables solo existen en la copia de medición.
- Comparación adicional de cada backend contra el renderizador 21d6c68 compilado con el backend correspondiente en Windows. En la copia original solo se habilitó gles en el manifiesto y se permitió force_fallback_adapter para WARP. Se usó el mismo modo rápido de tres frames y se compararon 10 PNG por backend. OpenGL 4.6 NVIDIA, Vulkan Intel y DX12 Microsoft Basic Render Driver dieron un máximo por canal de 1/255. Evidencia en target/glass/base-gl, gl, base-vulkan, vulkan, base-warp y warp. Cambiar de driver sí produce diferencias, de hasta 147 en la comparación OpenGL NVIDIA frente a DX12 Intel. No comparar referencias de controladores distintos.
- bd0050b, corrida backends. 110 PNG con máximo de 1/255, 63 pruebas aprobadas y 5 ignoradas. Las ventanas reales de idle-default, idle-gl e idle-warp presentaron al iniciar y registraron cero draws y cero presents durante los tres intervalos de 3 s. No se probó una pérdida real del dispositivo ni una iGPU física limitada a 2048.
- 5.1 Saneamiento de Clippy aislado. Además de las dos firmas de ui.rs, al ejecutar Clippy solo en desktop se detectaron un identificador entero de recurso Win32 y una inicialización de datos de prueba. Agrupar las coordenadas mantiene todos los valores. Se conserva el identificador Win32 1 mediante without_provenance, ya que dangling de u16 produciría una dirección diferente. El único cambio en wallpaper.rs es del test. Ver corrida lint.
- b005e7c, corrida lint. Clippy limpio. Una ejecución de seeking_reports_the_target_immediately_and_never_steps_back falló en recovery.rs:174 con 40468271800 → 40000000000. La suite completa pasó al repetirla sin cambios de audio. Ver target/lint-retry-tests.log.
- Ensayo blit. Usar COPY_DST en todas las GPU elevó la mediana en Intel UHD, de 157,29 a 165,52 µs en Home. Descartado en hardware. En WARP el último frame de Home de la prueba rápida pasó de 21,46 a 1,10 ms con la copia y 10 capturas dentro de tolerancia. Se restringe a adaptadores de tipo CPU que admitan COPY_DST. El instrumento mide la copia entre marcas de tiempo del encoder o recurre a la CPU si faltan. Ninguna consulta se pide en producción. Ver corrida final y warp-final.

## Cierre y resultados reproducibles

7b56e76 pasó 63 pruebas con 5 ignoradas y Clippy estricto. El aviso de incompatibilidad futura de proc-macro-error2 procede de Cargo. La copia de laboratorio con pérdida simulada devolvió SurfaceLost una vez, recreó el dispositivo y presentó de nuevo. Después de minimizar y restaurar se observó una tercera inicialización y presentación en WARP. Ver `target/restore.log`. También se comprobó el límite solicitado de 2048 mediante la copia de laboratorio con `python tools/glass/prepare.py limit2048`. Las 10 capturas rápidas se compararon con el original y dieron un máximo de 1/255.

### Reproducción y evidencias

- En una copia nueva, primero ejecutar `python tools/glass/prepare.py original`, la orden cargo rustc de la sección de reproducción y `python tools/glass/run.py base`. Esto usa git show sobre 21d6c68 para obtener los archivos de la UI en la copia, manteniendo el manifiesto con GL disponible. Repetir con `python tools/glass/prepare.py`, la misma compilación y `python tools/glass/run.py final`. Usar nombres distintos si existen las carpetas. El instrumento original de 6ea3975 sigue disponible en el historial.
- En ambos casos se ejecuta el binario de laboratorio, sin pasar argumentos a la aplicación instalada. Para la serie WARP usar en una sesión separada de PowerShell `$env:WGPU_BACKEND='dx12'` y `$env:GLASS_TEST_CPU='1'`. Para GL o Vulkan usar solo el backend respectivo. Omitir GLASS_QUICK para la serie completa. No mezclar un ejecutable de laboratorio original con las capturas finales.
- `python tools/glass/report.py target/glass/base target/glass/final` verifica el conjunto completo y termina con error si hay píxeles fuera de tolerancia. `python tools/glass/compare.py base final` genera el [visor Intel](target/glass/index.html) y [CSV de diferencias](target/glass/comparison.csv). `python tools/glass/compare.py warp-reference warp-repeat` genera el [visor WARP](target/glass/warp-repeat-index.html). Conservar las carpetas contiguas de PNG. Los archivos de target son locales y se pierden con cargo clean.
- La tabla toma los registros base y final para la Intel. Para WARP toma warp-reference y warp-repeat, la repetición sin compilación simultánea. Descartar los tiempos de warp-base y warp-final para comparar rendimiento porque coincidieron con otras tareas intensivas. El total incluye el trabajo gráfico entre inicio y fin de pases y la copia final si corresponde. No representa la latencia de la aplicación, la espera de vertical ni la decodificación.
- Se compararon 110 PNG por serie completa en cada adaptador, desde el mismo controlador y con orden idéntico. Máximo RGBA de 1, 1, 1, 0. Cero píxeles sobre el umbral. El primer y último frame de cada caso se capturaron por separado. El cronómetro simula de 13,000 a 13,733 s, sin salto de línea activa durante el periodo medido. Las fases de onda y vinilo avanzan de forma determinista. Los nueve layouts tienen cobertura en Song y Lyrics. Video aplica el layout clásico por diseño. No se midió una transición continua de todas las rutas ni contenido WebView.

| Escena | Intel DX12 ms antes → después | Factor | WARP ms antes → después | Factor | Texturas MiB antes → después |
|---|---:|---:|---:|---:|---:|
| Home | 1,035 → 0,161 | 6,41× | 64,775 → 0,957 | 67,68× | 26,28 → 24,41 |
| Now Playing | 1,114 → 0,154 | 7,25× | 72,468 → 0,791 | 91,62× | 26,28 → 22,28 |
| Letras | 2,097 → 0,151 | 13,88× | 87,902 → 0,829 | 106,01× | 26,28 → 22,28 |
| Settings | 1,036 → 0,160 | 6,47× | 62,744 → 1,037 | 60,49× | 26,28 → 24,54 |
| Fondo cambiante | 1,856 → 1,802 | 1,03× | 126,201 → 126,682 | 1,00× | 29,28 → 23,53 |

Los draws iniciales por escena principal eran 24, 23, 12 y 26. En régimen estable quedan 5 en Intel y 4 más una copia en WARP. El fondo cambiante conserva 26. El p95 final de Intel fue 0,187, 0,166, 0,172, 0,173 y 1,853 ms respectivamente. El inventario incluye el máximo entre las dos capturas de cada caso, sin sumar dos veces los niveles de blur compartidos. El informe del asignador al final de la serie Intel pasó de 39 387 136 a 33 292 288 bytes asignados y de 75 628 544 a 83 886 080 reservados. La reserva aumentó y no se atribuye a VRAM residente. WARP emplea memoria del sistema.

### Pendientes reales para otra sesión

- [ ] Reducir más la memoria. No se logró el 50 %. Investigar la residencia de miniaturas fuera de pantalla y medir también CPU, RAM, latencia de scroll y fallos de caché antes de aceptar un intercambio. Revisar la reserva por bloques de wgpu. No asumir que una reducción lógica baja la reserva.
- [x] Mejorar el coste con contenido en movimiento. Ver Segunda sesión. Queda abierto el caso en que cambia toda la ventana, como scroll y vídeo de fondo, con mejoras de 5 a 10 % por frame. Falta medirlo con un vídeo local real y con la decodificación incluida.
- [ ] Vulkan en Intel. 15 píxeles de Motion-Hover, Motion-Songs, Motion-Video y Settings-PlayerLyrics se desvían entre 3 y 7/255 frente a 21d6c68. Ya ocurría en 0b9f8b9 y los valores no cambiaron en la segunda sesión. Buscar el commit anterior que los introdujo.
- [ ] Comprobar hardware antiguo físico, OpenGL ES nativo y llvmpipe en otro equipo. OpenGL 4.6 de Windows no acredita GLES nativo. La prueba de límites fue a 1280 × 820. No se implementó división en baldosas para superficies o imágenes individuales mayores que el límite del dispositivo. Probar también agotamiento de páginas de glifos en una sola composición y alta densidad de pantalla.
- [ ] Si vuelve a fallar la prueba de seek, conservar el log y tratarlo en una tarea de audio autorizada por separado. No se cambió el motor de audio.

## Segunda sesión | Contenido en movimiento

La primera serie medía sobre todo escenas donde solo avanza el progreso. 00aea8c agrega ocho escenas de 45 frames con seis capturas cada una. Son scroll de Home y de canciones, hover deslizante, letras con cambio de línea, vinilo, ReflectPulse y ReflectGlass con niveles de audio variables, y vídeo de fondo de 1024 × 1024 a 30 imágenes por segundo con interfaz a 60. `GLASS_ONLY=Motion` limita la corrida a ellas. La columna cpu del CSV es el tiempo de Renderer::draw en perfil dev y no sirve como tiempo de producción.

### Cambios conservados

- 97edb1e y 476781f. Los glifos desenfocados se calculan una vez en CPU y se guardan en el atlas. La primera versión de 8 bits se desviaba 4/255 y con raíz cuadrada aún fallaba en 15 píxeles en OpenGL. Se guardan 16 bits en dos mitades R8 contiguas y se reproduce la fracción de 8 bits del filtrado bilineal.
- c4c218a. No se dibuja la base nítida si un blur opaco cubre toda la ventana.
- edb16e3. El daño se propaga por base, pirámide, vidrio escalado y composición con márgenes por tap, bilineal y lente. Los paneles se comparan uno a uno. Con dos frames seguidos que cambian más de tres cuartos de la ventana se dibuja directo a la superficie.
- d2f9d9d y el commit siguiente. El interior del vidrio compuesto sale antes del cálculo de borde y las sombras omiten la zona tapada por un panel opaco.
- La composición se libera tras 30 frames seguidos de movimiento a ventana completa.

### Ensayos descartados

- Kernel de glifo separable por píxel. Solo 4 % menos en letras.
- Fundir el oscurecido con el fondo en un solo quad. Ahorraba unos 145 µs, pero se desvía 13/255 porque el original cuantiza a 8 bits lineales entre ambas capas. Reproducir ese redondeo en el shader dejó 22 664 píxeles fuera en Wallpaper-75-0.

### Resultados

Media de GPU en µs de los frames 10 a 44, porque vídeo alterna frames caros y baratos. Columnas 21d6c68, 0b9f8b9 y 476781f para Intel UHD en DX12. Original y final para el resto.

| Escena | Intel DX12 | NVIDIA OpenGL | WARP ms |
|---|---:|---:|---:|
| Scroll Home | 1095 → 1071 → 1005 | 650 → 292 | 67,9 → 63,4 |
| Scroll canciones | 870 → 850 → 789 | 360 → 252 | 54,5 → 47,4 |
| Hover | 1085 → 1022 → 327 | 711 → 91 | 81,6 → 10,5 |
| Letras | 2649 → 2169 → 490 | 788 → 114 | 111,1 → 21,4 |
| ReflectPulse | 1310 → 1328 → 587 | 710 → 197 | 105,8 → 29,2 |
| ReflectGlass | 1816 → 1793 → 1356 | 787 → 362 | 106,9 → 74,2 |
| Vídeo de fondo | 1475 → 969 → 880 | 826 → 246 | 118,7 → 53,0 |

- Vinilo no cambió de forma apreciable frente a 0b9f8b9. Su mediana pasó de 413 a 395 µs y la media final de 571 incluye frames atípicos.
- Desviación máxima frente a 21d6c68. Intel DX12 1/255 en 158 PNG. OpenGL y WARP 2/255 en 158 PNG cada uno. Vulkan conserva los 15 píxeles anotados en pendientes, con los mismos valores que 0b9f8b9, y ninguno nuevo.
- Memoria. Letras sube de 22,28 a 23,03 MiB por las máscaras. ReflectPulse pasa de 18,28 a 23,03 y ReflectGlass de 20,53 a 25,29 MiB porque ahora conservan la composición durante la animación. El máximo de las escenas estáticas no cambia salvo Letras, y Wallpaper-75, que sube de 23,53 a 28,29 MiB en su primer frame.
- 68 pruebas aprobadas y 5 ignoradas, Clippy limpio y cero draws en reposo visible, minimizado y oculto en la aplicación. Ver target/glass2-tests.log, target/glass2-clippy.log y target/idle-motion.log.
- Corridas. m-orig, m-head y m-final2 en Intel. m-gl-orig, m-gl2, m-vulkan-orig, m-vk2, m-warp-orig y m-warp2 para los tiempos del resto. full-gl, full-vulkan y full-warp con sus -orig para las 158 capturas.
