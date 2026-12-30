# DEM HCE-NX V27 · Calibración de la segunda lectura

Usar el parche V27 directamente sobre V24, sin aplicar ningún parche intermedio. La huella SHA-256 del manifiesto original de V24 es `12f72067b6e4f731c8e20958dd8a72e4ed2fedf339e9eadb3ebccb9ee62d879b`. Se conservan las notas y pruebas de V25 y V26 para reproducir la evolución. El ejecutable ARM64 usa los doce recursos y la biblioteca ONNX de V24. El comprobador incluido en el paquete histórico de V24 sigue midiendo V24.

## Motor

Las llamadas para comparar frases en Studio conservan las comprobaciones de hechos de V26. La nueva calibración se aplica a respuestas locales válidas sin alertas pendientes cuando cada frase tiene al menos cinco palabras y hay evidencia suficiente de las dos redes. Lee doce señales numéricas del par y de la primera decisión. Incluye el coseno de E5, el margen de BETO, la relación de longitudes, la coincidencia de palabras y la vía de inferencia. No recibe el nombre del conjunto, el identificador de fila ni los resultados esperados.

El modelo combina 64 árboles de profundidad máxima dos. Los parámetros se incluyen al compilar desde tools/nx-native/src/equivalence27.json. El valor calculado es un margen, sin interpretación como probabilidad. Si no puede obtenerse una puntuación válida se conserva la decisión anterior. La verificación no activa herramientas ni descarga nuevos modelos.

Se comparó una regresión logística con los árboles mediante cinco particiones de 1.247 respuestas de desarrollo derivadas de pruebas anteriores. Los resultados de esta comparación son internos. Cada par se asignó a una partición mediante su huella. Frases similares o repetidas en el desarrollo pueden correlacionar las particiones. La selección del margen de −0,50 buscó menos falsos negativos sin elevar los falsos positivos en el total de validación interna. Las respuestas antiguas de PAWS-X y Sushi son ahora casos de regresión. Los resultados sirven para encontrar errores y no certifican generalización.

## Evaluación final

Antes del ajuste se eligieron 300 pares adicionales de la parte de validación de PAWS-X y 300 pares adicionales de la prueba de STS-B traducida al español. Se excluyeron frases completas ya utilizadas, incluso al intercambiar el orden. STS17 agotó sus índices en las dos rondas anteriores. Esta nueva mezcla se compara únicamente con V24 ejecutada sobre los mismos textos.

Se preservan las etiquetas binarias de PAWS-X. En STS-B se usa el umbral de 4 sobre 5 inclusive registrado antes de abrir los resultados. La escala original es gradual. El objetivo local es superar 570 aciertos de 600. Contar las revisiones y los errores como fallos. Esta cifra no describe todas las funciones de DEM. Las fuentes originales y los hashes aparecen en la evidencia. No volver a tratar estos pares como inéditos.

## Comprobación

El archivo de evidencia se recalcula con Python estándar y sin conexión. La repetición de la inferencia requiere los recursos de V24, el ejecutable compilado, PyArrow y los archivos de origen descritos en las notas de V25. Las variables representan rutas locales. Ejecutar las dos últimas órdenes por separado para cada versión y conservar originales distintos.

```bash
sha256sum -c --quiet SHA256SUMS.txt
cargo test --locked --offline --features nx-bilingual
cargo test --locked --offline
cargo test --locked --offline --manifest-path tools/nx-native/Cargo.toml
cargo build --locked --offline --features nx-bilingual
python3 tests/nx_score27.py "$EVIDENCE"
python3 tests/nx_behavior26.py "$DEM_BIN" "$MODELS"
python3 tests/nx_bench27.py "$DEM_BIN" "$MODELS" "$PAWS_DEV" paws >paws.jsonl
python3 tests/nx_bench27.py "$DEM_BIN" "$MODELS" "$STSB_ES_TEST" stsb >stsb.jsonl
```

Para auditar V25 y V26 usar tests/nx_audit26.py con la evidencia de V26. Los comprobadores no requieren subir informes a un servicio externo. Los registros de emulación se mantienen separados de las pruebas de un teléfono físico.
