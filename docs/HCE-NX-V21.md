# HCE-NX V21 en Studio

## Uso

Abre **+ → Comparar y traducir** en el chat. Escribe dos frases en español para comparar sus significados o traduce la primera al inglés. El chat también reconoce «¿Significan lo mismo “A” y “B”?», «Compara “A” con “B”» y «Traduce al inglés» seguido del texto. Las formas de terminal en el chat son `:comparar A || B` y `:traducir texto`. Hay un límite de 4096 bytes por frase. El borrador independiente del cuadro de chat se conserva al enviar desde el formulario.

El análisis se guarda como una consulta local en el proyecto activo. Los textos se consideran datos. La ruta termina antes del planificador, los complementos y cualquier edición de archivos o de Studio. Se mantienen los controles de sesión, proyecto, secretos y pausa de modelos. Los demás mensajes siguen sus rutas habituales. La traducción selectiva se aplica a equivalencia semántica. No se ha habilitado una reescritura de todo el diálogo.

## Motor

- La entrada española se clasifica con el modelo mBERT INT8 de V20. Si el valor absoluto del margen es inferior a 2,5, se repite la lectura en orden inverso. Si las lecturas discrepan de signo o al menos una tiene valor absoluto inferior a 1,5, se traducen las dos frases con Marian. El margen final da el mismo peso al promedio de las dos lecturas españolas y al margen inglés. Los márgenes son diferencias de logits, sin interpretación probabilística.
- Se conservan el modo directo, la traducción explícita, la lectura en inglés y la interfaz JSONL de V20. Ante un fallo de traducción la CLI devuelve la lectura original identificada con `fallback`. Studio en ese caso indica que falta verificación.
- Studio revisa primero diferencias de cifras, sustituciones de nombres, literales técnicos y algunos contrastes de sentido o tiempo. Estas reglas pueden retener paráfrasis válidas y omitir otras contradicciones. La revisión de nombres busca un término con mayúscula distinto en cada lado una vez comparadas todas las palabras en minúscula. Así admite cambios de posición, pero puede pasar por alto la omisión de una persona o lugar. Pedir revisión cuenta como abstención. Una respuesta afirmativa nunca equivale a permiso para actuar.
- Cada proceso mantiene un hilo para la cola local con dos plazas de espera. Tras 180 segundos sin trabajo libera las sesiones. Las traducciones de un par pueden solaparse si hay al menos dos hilos disponibles. Solo se usa ORT CPU. El decodificador reutiliza buffers y cada traducción mantiene su propia caché. No se guarda una caché de consultas entre proyectos. Se conserva el historial normal de cada proyecto.
- La espera de Studio vence a los 120 segundos. Detener una tarea descarta la respuesta pendiente. Un cálculo nativo ya iniciado puede continuar hasta que termine. La primera clasificación verifica y abre los modelos y la primera traducción añade la carga de Marian.

## Compilación y ejecución local

Aplicar el parche V21 a la base V20 íntegra. Conservar el runtime y los seis archivos de datos de V20. Las huellas se encuentran en `tools/nx-native/src/bilingual.json`. La versión compilada con `nx-bilingual` necesita la biblioteca dinámica incluso al iniciar otras rutas. La compilación normal sigue disponible sin ORT. Los activos no se descargan en tiempo de ejecución. La interfaz integrada queda disponible en proyectos nuevos. Los borradores personalizados existentes se conservan.

Para compilar se requieren los encabezados de ORT 1.23.2, la biblioteca correspondiente al destino, Rust y las dependencias del archivo de bloqueo. En Android se usó el NDK r27d, el destino aarch64-linux-android y el enlazador de API 24 con alineación de 16 KiB. El binario de ensayo usa optimización de nivel 1, 16 unidades de generación de código y LTO desactivado.

```sh
export NX_ORT_INCLUDE=/ruta/headers
export NX_ORT_LIB=/ruta/lib
export LD_LIBRARY_PATH="$NX_ORT_LIB${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
cargo build --offline --locked --features nx-bilingual
export DEM_NX_ASSETS=/ruta/activos
export DEM_LOCAL_ONLY=1 DEM_COST_POLICY=local-only DEM_HCE=1 DEM_HCE_NX=1
./target/debug/deus-ex-machina --serve -w 0
```

Con un ejecutable ya compilado en una carpeta privada de Termux, ubicar allí también `libonnxruntime.so` ARM64, usar esa carpeta como primer elemento de `LD_LIBRARY_PATH` y definir `DEM_NX_ASSETS` o usar `models/nx` junto al ejecutable. Evitar ejecutar desde almacenamiento compartido. No hace falta root ni un servidor de modelos externo.

## Pruebas reproducibles

```sh
cargo test --offline --locked --features nx-bilingual
cargo test --offline --locked
python3 tests/nx_studio21.py "$DEM_BIN" "$DEM_NX_ASSETS"
python3 tests/nx_studio21.py "$DEM_BIN" "$DEM_NX_ASSETS" --missing
python3 tests/nx_browser21.py "$DEM_BIN" "$DEM_NX_ASSETS"
python3 tests/nx_offline19.py tests/nx_bench21.py "$DEM_V20" "$DEM_BIN" "$DEM_NX_ASSETS" test.parquet validation.parquet
python3 tests/nx_studio_bench21.py "$DEM_BIN" "$DEM_NX_ASSETS" test.parquet --holdout-b
```

El navegador de prueba requiere Playwright y Chromium. Se puede fijar la ruta con `DEM_CHROMIUM`. La comparación de motores usa la muestra A de 300 pares de PAWS-X en español. La revisión final de Studio usa la muestra B de otros 300 pares. La evidencia conserva también el recorrido de Studio anterior a la corrección en la muestra A. La CLI mide el recorrido de inferencia y conserva por separado el dictamen anterior a la revisión. Studio mide el comportamiento de la API real, incluidos los casos retenidos. El tiempo observado por el cliente incluye solicitudes HTTP y sondeo. La evaluación con el proceso local de Studio necesita acceso a loopback. El ensayo CLI se ejecuta en Linux con red de salida deshabilitada. Los cortes, índices y huellas están en `tests/nx_selection21.json`, `tests/nx_selection21b.json` y en la evidencia de la versión.

Para la aceptación en Android, el siguiente ensayo debe correr localmente dentro de Termux. Usa un proyecto temporal, revisa arquitectura y usuario y registra batería y temperatura si la API correspondiente está disponible. No instala componentes ni envía nada. El informe es un autorreporte, sin certificación de hardware. Queda pendiente hasta disponer de una ejecución física verificable.

```sh
python3 tests/nx_studio21.py "$DEM_BIN" "$DEM_NX_ASSETS" --physical --repeat 10
```
