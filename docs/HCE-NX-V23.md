# V23 · Comparación en Studio

Esta revisión se aplica sobre V22 y reutiliza los diez recursos verificados con SHA-256 y ONNX Runtime 1.23.2. La configuración de archivos y el procedimiento de control físico se describen en HCE-NX-V22.md. Para el control físico se usa el binario V23.

## Cuándo se usa cada modelo

Solo en frases de al menos ocho palabras por lado, sin alertas de datos, BETO decide por sí solo si la magnitud de su margen alcanza 4. Si no, BETO y mBERT deben coincidir con magnitud mínima de 1,5. Para una frase corta o con alertas se conserva 2,5 y se exige otra lectura. En caso de duda se recurre a los tres modelos y a ambas direcciones. La traducción se solicita con magnitud combinada inferior a 0,65. En frases cortas se mantienen también los disparadores de incertidumbre de mBERT. Las respuestas indican la ruta utilizada.

Un cambio aislado de tilde aguda dentro de un nombre compuesto puede resolverse con dos votos positivos de margen superior a 1, un margen combinado superior a 1 y coincidencia exacta del texto circundante. La ñ y la n se distinguen. Hay un tratamiento limitado para palabras frecuentes en nombres institucionales bilingües. Se conserva la revisión de conflictos sin resolver, los datos técnicos, las cantidades y el alcance dudoso de las negaciones. Ninguna de estas reglas autentica la identidad real de dos personas.

## Pruebas locales

La selección se hizo con las dos columnas de texto, excluyendo 1.440 índices anteriores, la validación y los duplicados en ambos sentidos. La misma lista se procesa en las tres versiones con un servidor temporal por ejecución. Las etiquetas se agregan posteriormente. El resultado principal incluye las abstenciones como fallos. Los controles sintéticos no forman parte de la puntuación.

```sh
python3 tests/nx_routes23.py ./DEM-V23-android-arm64.bin ./models/nx
python3 tests/nx_studio21.py ./DEM-V23-android-arm64.bin ./models/nx --v22 --physical --repeat 3
python3 tests/nx_score23.py DEM-HCE-NX-Evidencia-V23.json
```

El nombre del control y el argumento --v22 indican la primera versión que incorporó esos 20 controles. La prueba en Termux necesita la biblioteca compartida de ARM64 junto al binario y permisos de ejecución en almacenamiento privado. Para ejecutar el primer comando hay que incluir esa carpeta en LD_LIBRARY_PATH. El control --physical lo configura por su cuenta y rechaza un host incompatible. La emulación solo permite probar el ejecutable y su interacción con Studio.
