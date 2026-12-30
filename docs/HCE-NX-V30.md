# DEM · V30 privada para Android ARM64

La versión conserva el nombre DEM y la versión de la aplicación 2.0.0. V30 identifica la revisión experimental. El ZIP ejecuta un diagnóstico local y aislado en Termux. Los proyectos existentes no se abren. Se mantiene la configuración de producción de cada usuario.

## Qué cambia

- La aplicación rechaza el marcador de traducción reservado antes de poner el trabajo en la cola. El motor también lo comprueba antes de abrir los modelos de traducción. Se conserva la comprobación interna al traducir fragmentos.
- El vocabulario se lee en bloque. Cuando hay al menos cuatro procesadores disponibles, la carga solapa la apertura de la sesión con la lectura del tokenizador. Los dos primeros votos necesarios para frases cortas y los dos votos inversos se pueden calcular en paralelo. Cada operación adicional tiene una alternativa en serie y termina antes de liberar los recursos. El ejecutable conserva los controles de integridad de los modelos. No se memorizan veredictos para acelerar las pruebas.
- El destino ARM64 habilita la implementación de SHA-256 acelerada de la dependencia RustCrypto con detección de CPU. La variante en software sigue disponible. La verificación completa de archivos ocurre antes de abrir cada recurso.
- Con `DEM_NX_PROFILE=1`, el proceso escribe en la salida de errores los tiempos de verificación, apertura de sesiones, tokenizadores y creación del vocabulario en microsegundos. Las fases pueden solaparse. Sumarlas inflaría la duración. El informe solo acepta nombres del catálogo y contadores reconocidos.
- Para investigar la concurrencia en un laboratorio se admite `DEM_NX_SERIAL=1`. El control afecta al solapamiento del motor local y a los dos órdenes de comparación.

## Prueba en el teléfono

La instrucción de `LEEME.txt` ejecuta cuatro procesos en el orden V29, V30, V30, V29. En cada ronda comprueba 30 respuestas y repite cuatro tareas durante un minuto, hasta el final del ciclo en curso. Varios controles exigen que se rechace una petición. El caso de traducción válido se prueba inmediatamente después del marcador reservado para medir el coste de ambos juntos.

El diagnóstico registra la temperatura de la batería, su porcentaje, el estado de conexión y el contador de carga que exponga Termux. Se conserva el valor bruto porque cada dispositivo puede exponer una escala distinta. Una lectura ausente queda sin valor. La consulta espera hasta cuatro segundos y distingue comando ausente, tiempo agotado, errores de ejecución, JSON inválido y datos incompletos. El umbral configurado de 43 °C se aplica a muestras de batería y detiene las rondas restantes.

La duración de petición incluye las consultas del verificador y el sondeo del estado cada 120 ms. El tiempo del motor se calcula por separado. Una ronda detenida o sin datos completos queda marcada como parcial. El resultado de Termux es un autoinforme sin atestación de hardware.

Desde la carpeta `codigo`, el siguiente comando valida el informe físico. Devuelve 0 para el ensayo completo y un código distinto ante un resultado parcial o inválido.

```bash
python3 tests/nx_report30.py /ruta/DEM-Android-V30-XXXXXXXX.json
```

## Comprensión en español

El comparador predeterminado conserva la ruta de V29. Existe un clasificador de textos largos activable expresamente al iniciar el servidor de desarrollo con `DEM_NX_NARRATIVE=1`. El diagnóstico está aislado de esa variable. Los mensajes de una conversación no pueden activar el clasificador. Se mantienen los controles de nombres, roles, cantidades y literales.

El modelo de 112 árboles usa 20 características simétricas de vocabulario, orden y similitud obtenidas con E5 y BETO. Requiere al menos 12 palabras en la frase más corta y 24 en la mayor. Omite los pares con coeficiente Dice de palabras de 0,55 o más, cambios de números o reordenamientos importantes. Estas restricciones se ajustaron con las regresiones históricas. El corte de decisión se eligió en validación interna con cinco particiones. Se combinaron 4360 ejemplos de desarrollo previos con 622 pares de 2014. Cuatro de 626 pares de 2014 superaron la longitud de entrada disponible.

El archivo `tests/nx_selection30.json` fija 107 pares de 2015 antes de puntuar las predicciones. Excluye textos normalizados de los conjuntos anteriores, del material de 2014 y de las dos pruebas previas de 2015. Las etiquetas se consultaron después de generar las dos series. La exposición durante el preentrenamiento se desconoce. Se considera positiva una puntuación de al menos 3 de 4 en esta tarea binaria. Las revisiones cuentan como desaciertos.

El primer prototipo de uso amplio perdió aciertos en PAWS-X. La segunda variante redujo los falsos positivos en la muestra nueva, pero perdió recuperación de positivos y exactitud equilibrada. Por eso queda desactivada. Los resultados numéricos y los tiempos están en `INFORME.md`, en la raíz del ZIP.

## Reproducción

Los 12 recursos se incluyen en `models`. El proyecto conserva las versiones de Rust y Cargo de la serie 1.101.0, el NDK r27d, API 24 y ONNX Runtime 1.23.2 usados en el ensayo. La compilación requiere los encabezados C de ONNX Runtime y las bibliotecas correspondientes al destino. Configura `NX_ORT_INCLUDE`, `NX_ORT_LIB` y la ruta de carga dinámica. Para Android, usa el compilador cruzado de NDK y `-C link-arg=-Wl,-z,max-page-size=16384`. El verificador físico incluye las huellas de los dos ejecutables distribuidos. Si se genera otra compilación, su huella puede variar. En el laboratorio se usa `--lab` o `--lab-load`.

```bash
sha256sum --quiet -c SHA256SUMS.txt
python3 tests/nx_report29_test.py
python3 tests/nx_report30_test.py
python3 tests/nx_score30.py ../evidencia/V30.json
cargo test --locked
cargo test --locked --features nx-bilingual
cargo test --locked --features nx-bilingual --example termux_check28
cargo test --locked --manifest-path tools/nx-native/Cargo.toml
cargo build --locked --release --features nx-bilingual --target aarch64-linux-android --bin deus-ex-machina --example termux_check28
```

Para recalcular el modelo, las fuentes y los nombres locales de los corpus se detallan en `HCE-NX-V29.md`. Las rutas de las variables son absolutas. `LOG28` apunta al archivo privado original de evidencia de V28. Se requieren PyArrow, NumPy, scikit-learn, ONNX Runtime y tokenizers. El recuento de `V30.json` solo necesita Python y la carpeta de código.

```bash
python3 tests/nx_develop30.py freeze "$CORPUS"
mkdir -p "$TRABAJO"
rustc --edition 2021 -O tests/nx_row28.rs -o "$TRABAJO/row"
for m in e5 beto
do
  python3 tests/nx_develop30.py extract "$CORPUS" "$MODELOS" "$m" > "$TRABAJO/$m.f"
done
python3 tests/nx_fit30.py "$CORPUS" "$TRABAJO" "$LOG28" "$TRABAJO/row"
python3 tests/nx_blind30.py "$CORPUS" "$V30" "$MODELOS" new
python3 tests/nx_blind30.py "$CORPUS" "$V30" "$MODELOS" --experimental new
python3 tests/nx_assets30.py "$V30" "$MODELOS"
```

El ZIP incluye todo el código de esta revisión y un parche incremental sobre V29. Quien use la carpeta de código completa no necesita aplicar el parche.
