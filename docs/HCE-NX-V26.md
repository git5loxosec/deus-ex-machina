# DEM HCE-NX V26 · Comprobación de cantidades y paráfrasis

## Aplicación

La entrega es un único parche acumulativo sobre V24. Mantener una copia del árbol original. Su manifiesto debe tener huella SHA-256 `12f72067b6e4f731c8e20958dd8a72e4ed2fedf339e9eadb3ebccb9ee62d879b`. La versión intermedia V25 forma parte de la auditoría y no requiere aplicación separada. Los modelos y los dos runtimes de prueba permanecen en las versiones utilizadas con V24. Los datos de evaluación no se compilan en DEM.

```bash
sha256sum -c --quiet SHA256SUMS.txt
git apply --check "$PATCH_V26"
git apply "$PATCH_V26"
sha256sum -c --quiet SHA256SUMS.txt
```

Para compilar, configurar las rutas de ONNX Runtime y los recursos mencionados en HCE-NX-V25.md. La variante Android se construyó con el NDK r27d, API 24, destino aarch64-linux-android y alineación de carga de 16 KiB. El ejecutable necesita libonnxruntime.so para ARM64 y los doce recursos privados de V24. El paquete de diagnóstico anterior contiene su propio binario de V24. Ejecutarlo por sí solo no prueba V26.

## Comportamiento

Se mantiene el selector entrenado de V25. Si el modelo español es favorable y la decisión semántica negativa es dudosa, Studio puede pedir una segunda lectura local. El desacuerdo por sí solo no fuerza una afirmación. Ante una diferencia de nombre con respaldo sólido en español, la traducción local comprueba si coinciden los nombres en inglés y si existe una referencia compartida. Quedan fuera cambios puntuales y expresiones protegidas. Esta comprobación puede elevar la latencia en textos ambiguos y la traducción puede equivocarse.

Los recuentos iniciales de dos a veinte admiten letras y cifras delante del mismo sustantivo plural. El filtro distingue algunos cambios directos, cantidades compuestas y enumeraciones. El análisis se limita a patrones verificables. Los nombres, los literales y las cantidades dudosas conservan la revisión. Frases con lenguaje figurado, múltiples hechos o sujetos implícitos pueden seguir fallando.

## Pruebas

```bash
cargo test --locked --offline --features nx-bilingual
cargo test --locked --offline
cargo test --locked --offline --manifest-path tools/nx-native/Cargo.toml
cargo build --locked --offline --features nx-bilingual
python3 tests/nx_routes23.py "$DEM_BIN" "$MODELS"
python3 tests/nx_behavior26.py "$DEM_BIN" "$MODELS"
python3 tests/nx_studio21.py "$DEM_BIN" "$MODELS" --v22
python3 tests/nx_audit26.py "$EVIDENCE"
```

El último comando comprueba ambas mediciones, las regresiones y la recuperación de los ocho casos de PAWS-X perdidos entre V23 y V24. Solo necesita la biblioteca estándar de Python y el parche aplicado. Usar Python sin opciones de optimización. El parámetro --v22 habilita casos adicionales de compatibilidad de la API.

## Conjunto de confirmación

La primera comparación V24 frente a V25 se realizó con 600 pares. Tras ver ese resultado se reservaron **otros 450** antes de modificar el código de V26. La prueba de confirmación conserva los mismos archivos de origen, criterio de equivalencia, tratamiento de revisiones y semilla por conjunto registrada en tests/nx_selection26.json. Se excluyeron textos previamente utilizados normalizando Unicode, caja y puntuación. Se emplearon 200 índices nuevos de PAWS-X de validación, los 50 pares restantes de STS17 ES-ES y 200 pares nuevos de STS-B traducido. Se informa la proporción de aciertos sobre los 450 y, de forma secundaria, la media de los tres porcentajes por fuente. Para superar el 95 % se necesitan al menos 428 aciertos.

Los 796 pares heredados y la repetición de los 600 casos de V25 son dos regresiones distintas. Los grupos no se suman. La comparación directa dentro de cada grupo se realiza sobre los mismos textos. La prueba de confirmación utiliza dos criterios de referencia, la anotación binaria de PAWS-X y un umbral de 4 sobre 5 para las dos fuentes de similitud gradual. Esta es una evaluación específica del comparador de frases en español de Studio.

Usar un directorio de salida vacío por versión y los mismos datos y recursos. La repetición requiere PyArrow y el programa local de Studio. La evidencia conserva la selección, los hashes y el código de unión de etiquetas. Los nuevos textos de confirmación quedan consumidos tras el cálculo.

```bash
python3 tests/nx_bench26.py "$DEM_BIN" "$MODELS" "$PAWS_DEV" paws >paws.jsonl
python3 tests/nx_bench26.py "$DEM_BIN" "$MODELS" "$STS17_ES" s17 >s17.jsonl
python3 tests/nx_bench26.py "$DEM_BIN" "$MODELS" "$STSB_ES_TEST" stsb >stsb.jsonl
```
