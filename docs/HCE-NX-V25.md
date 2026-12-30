# DEM HCE-NX V25 · Verificación de equivalencia en Studio

## Decisión y límites

La vía selectiva combina E5 y BETO con tres regresiones logísticas entrenadas localmente. La primera estima la equivalencia en una escala de similitud. La segunda trata reformulaciones largas con poco vocabulario en común. La tercera decide si conviene comprobar cambios de significado en frases muy parecidas. El cálculo utiliza el coseno, el margen de BETO, las longitudes y los términos compartidos. Si detecta proximidad léxica y posible alteración de hechos, consulta además el clasificador multilingüe. Si faltan votos sólidos, procesa los dos órdenes del par y consulta ALBETO. La traducción al inglés conserva su activación selectiva y su contribución limitada.

La verificación de nombres, cifras y literales sigue teniendo prioridad. Un marcador deportivo puede usar dos puntos o guion. La expansión de una temporada solo se aplica a años consecutivos dentro de un contexto deportivo. Las pruebas incluyen identificadores, rutas, horas y años incompatibles. El mecanismo de comparación no autoriza acciones. No se añadieron dependencias de inferencia ni pesos nuevos al dispositivo.

Los resultados de clasificación pertenecen a la comparación de frases en español. El porcentaje combinado depende del conjunto y del umbral elegido. No extrapolarlo a tareas de ejecución, planificación, memoria o manejo de Studio. Las pruebas de seguridad y software no se agregan al denominador.

## Reproducción local

Aplicar el parche en una copia de V24. La huella SHA-256 del manifiesto de entrada debe ser `12f72067b6e4f731c8e20958dd8a72e4ed2fedf339e9eadb3ebccb9ee62d879b`. Mantener los 12 archivos y el runtime de V24. Los modelos se verifican con tools/nx-native/src/bilingual.json. La ruta de Android requiere ONNX Runtime para ARM64. El binario aislado depende de esos recursos. El paquete de diagnóstico de V24 comprueba su propia versión.

Con los recursos instalados, las variables del enlazador de ONNX Runtime configuradas y las dependencias de Cargo en caché, ejecutar desde el directorio del proyecto. DEM_BIN debe apuntar al ejecutable correspondiente. La batería del módulo nativo usa su propio archivo de bloqueo de Cargo.

```bash
sha256sum -c --quiet SHA256SUMS.txt
cargo test --locked --offline --features nx-bilingual
cargo test --locked --offline
cargo test --locked --offline --manifest-path tools/nx-native/Cargo.toml
cargo build --locked --offline --features nx-bilingual
python3 tests/nx_studio21.py "$DEM_BIN" "$MODELS" --v22
python3 tests/nx_routes23.py "$DEM_BIN" "$MODELS"
python3 tests/nx_behavior25.py "$DEM_BIN" "$MODELS"
python3 tests/nx_score25.py "$EVIDENCE"
```

El último comando usa Python estándar para recalcular los resúmenes desde las respuestas de la evidencia. Para repetir inferencias en un directorio de salida distinto por versión se necesita PyArrow. Las siguientes órdenes reciben como variables las rutas de los tres ficheros de datos y se ejecutan una vez por binario.

```bash
python3 tests/nx_bench25.py "$DEM_BIN" "$MODELS" "$PAWS_DEV" paws >paws.jsonl
python3 tests/nx_bench25.py "$DEM_BIN" "$MODELS" "$STS17_ES" s17 >s17.jsonl
python3 tests/nx_bench25.py "$DEM_BIN" "$MODELS" "$STSB_ES_TEST" stsb >stsb.jsonl
```

## Separación de los datos

Antes de entrenar se reservaron 200 pares por fuente mediante la selección fija de tests/nx_selection25.json. Se eliminaron los pares o frases individuales que aparecían en las reservas previas o el conjunto de desarrollo declarado. También se excluyeron repeticiones en el orden inverso y entre series nuevas. La normalización ignora puntuación y diferencias de mayúsculas. La selección no consultó la clasificación objetivo ni se equilibró mirando las clases.

- [PAWS-X ES](https://huggingface.co/datasets/google-research-datasets/paws-x/tree/4cd8187c404bda33cb1f62b49b001115862acf37/es) utiliza una reserva local del archivo oficial de validación. Se excluyeron los 960 índices de desarrollo ya utilizados y todos los textos de la partición oficial de prueba. Se conserva la clasificación binaria original. La prueba oficial agotada en V24 se usa únicamente como regresión.
- [STS17 ES-ES](https://huggingface.co/datasets/mteb/sts17-crosslingual-sts/blob/bb1de64ee6fd9ccd66e0bdbadcafe990f652d887/test/es-es.jsonl.gz) y [STS-B traducido al español](https://huggingface.co/datasets/PhilipMay/stsb_multi_mt/tree/3acaa3dd8c91649e0b8e627ffad891f059e47c8c/es) miden similitud de 0 a 5. Para esta prueba de transferencia se definió una respuesta afirmativa a partir de 4 inclusive. Es una decisión de evaluación local. Se mantuvieron todos los valores intermedios. La anotación original es gradual. La mezcla con PAWS-X no constituye una clasificación oficial de estos corpus.
- La interfaz local autenticada recibió únicamente frases. La primera consulta de calentamiento se guarda aparte. Los errores y las revisiones no cuentan como aciertos. El objetivo estricto exige 571 aciertos de 600. Se conservan los pares de V24 por separado para identificar qué errores se corrigieron y cuáles aparecieron. Se desconoce qué textos pudieron ver los modelos de terceros en su preentrenamiento.
- El archivo de evidencia conserva índices, huellas de los pares en orden, etiquetas incorporadas al final, respuestas, tiempos, scripts de ajuste y registros de comprobación. Las etiquetas de las tres muestras nuevas se abrieron para calcular los aciertos una vez cerradas las seis series. Desde entonces los 600 casos se consideran vistos y no deben presentarse como una prueba nueva.
