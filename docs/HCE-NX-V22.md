# Studio y comparación de frases en español

V22 añade una segunda opinión en español con BETO. Si mBERT y BETO coinciden y los dos márgenes tienen magnitud mínima de 2,5, la comparación termina ahí. En los demás casos se repite en ambos sentidos con los dos modelos y ALBETO. La combinación usa 0,20, 0,28 y 0,36, respectivamente, y resta 0,22. Estos son pesos de decisión aproximados. La salida no es una probabilidad.

Marian traduce ambas frases cuando el valor absoluto combinado baja de 0,65 o la primera lectura o la media de mBERT baja de 1,5 en valor absoluto. El margen medio inglés de mBERT se limita al intervalo de −4 a 4 y se pondera por 0,16. Ante un fallo de traducción se pide revisión. Los identificadores, cifras y nombres en conflicto impiden una afirmación. Una diferencia aislada en una relación reconocida permite contestar en negativo. Para otros cambios de datos hacen falta dos votos inferiores a −1 y una puntuación conjunta ≤ −0,65. Las diferencias de polaridad sin alineación se conservan para revisión. Estas heurísticas pueden fallar en alias, contexto y negaciones complejas.

## Archivos

El parche se aplica a la base V21 verificada. Los pesos y la biblioteca de ejecución van aparte. En la misma carpeta de modelos de V20 deben estar los seis archivos originales y los cuatro nuevos que enumera `tools/nx-native/src/bilingual.json`. Cada modelo y tokenizador se verifica al cargarlo. Si faltan los cuatro recursos nuevos, la comparación usa compatibilidad V21. Un conjunto parcial falla con un mensaje local. Los archivos no se descargan automáticamente. La interfaz JSONL bilingüe y la protección estricta de la línea de comandos siguen disponibles.

Para compilar desde el código se necesitan las cabeceras y la biblioteca de ONNX Runtime 1.23.2 para el destino, indicadas por `NX_ORT_INCLUDE` y `NX_ORT_LIB`. Activar `nx-bilingual`. Para uso privado de prueba, el ejecutable se guarda en el almacenamiento interno de Termux junto a `libonnxruntime.so` de ARM64. Con el proyecto en el directorio actual y los diez archivos en `models/nx`, el siguiente control registra solo consultas sintéticas y usa un proyecto temporal.

```sh
chmod 700 ./DEM-V22-android-arm64.bin
python3 tests/nx_studio21.py ./DEM-V22-android-arm64.bin ./models/nx --physical --v22 --repeat 3
```

El control comprueba ARM64, Termux, usuario sin privilegios, propiedades Android y huellas de modelos. Registra las huellas del binario y del runtime para cotejarlas con la evidencia. Si Termux:API ya está disponible, intenta leer batería y temperatura antes y después. Ninguna comprobación por software demuestra por sí misma que sea un dispositivo físico. Para aprobar el cierre se requiere la ejecución observada en el teléfono real. El adaptador de registro de QEMU queda fuera del teléfono.

## Repetición

La selección en `tests/nx_selection22.json` identifica 300 pares PAWS-X de la partición de prueba española. Ejecutar `tests/nx_studio_bench22.py` con el binario de cada versión, la carpeta de recursos y el parquet de prueba. El evaluador omite las etiquetas, conserva el texto de respuesta de Studio y comprueba en cada solicitud el proveedor local y la ausencia de acciones. Las etiquetas se agregan después de cerrar los dos registros. El criterio principal es el total de aciertos entre 300. Una revisión, un error y una falta de respuesta cuentan como fallo. Para validar el resumen de la evidencia basta ejecutar `python3 tests/nx_score22.py DEM-HCE-NX-Evidencia-V22.json`.

La prueba mide equivalencia de oraciones en español. No acredita por sí sola la precisión de la planificación de tareas, las herramientas ni la autonomía de DEM.
