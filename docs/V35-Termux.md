# DEM V35 para Termux ARM64

Prueba privada del motor local de Deus Ex Machina 2.0.0. El ZIP incluye los ejecutables de Android, el código fuente y un diagnóstico. No instala servicios, cambia la configuración de Android ni reemplaza tu proyecto. No necesita root, ADB, claves ni conexión a proveedores.

## Inicio

Guarda DEM35.zip con **Abrir con → Termux → Open directory**. Conserva DEM29.zip en Descargas o en `~/downloads`. Contiene los 12 recursos y la biblioteca de inferencia que se vuelven a verificar. Si conservas DEM34.zip, se comprueba su motor por SHA-256 para usarlo como referencia. Sin ese archivo se usa V35 con las dos optimizaciones nuevas deshabilitadas y el informe lo registra con `reference=false`.

Usa el mismo Termux ARM64 de V34 con Python 3.11 o posterior, unzip, el cliente termux-api y la aplicación Termux:API. Reserva unos 780 MB libres. Desconecta el cargador y deja enfriar el teléfono si está caliente.

```bash
cd ~/downloads && unzip -p DEM35.zip probar.sh | bash
```

Para comprobar solo los archivos, termina la orden con `bash -s -- --check` en lugar de `bash`. Si el ZIP está en la carpeta de descargas de Android puedes usar `cd /sdcard/Download` al principio. No descomprimas los modelos a mano.

1. Cuando se ofrezca el bloqueo de suspensión, escribe **s** y pulsa Enter para solicitarlo temporalmente. Puede aumentar el consumo. Si ya lo tienes activo, pulsa solo Enter para conservarlo.
2. Mantén Termux en primer plano durante la preparación. Pulsa Enter cuando lo indique y espera a ver **AHORA**. Apaga la pantalla con el botón lateral y deja el teléfono quieto. Las dos sesiones se ejecutan seguidas.
3. Regresa al sentir la vibración final. Si no vibra, comprueba el estado tras cuatro minutos. Si la prueba seguía corriendo al encender la pantalla, deja la confirmación final en blanco. Las preguntas no caducan.
4. Al terminar, escribe **s** y pulsa Enter si la pantalla permaneció apagada durante las mediciones. El resultado se guarda en `DEM-Android-V35-XXXXXXXX.json`. Verás la ruta exacta, normalmente en `/sdcard/Download` o en la carpeta personal de Termux.

Para detener la prueba usa Ctrl+C. El informe conserva los últimos datos guardados. Si Android cerró Termux de golpe, comprueba el estado del bloqueo de suspensión en su notificación. El diagnóstico se detiene a partir de 43 °C de batería o si no puede verificar el sensor al iniciar. La temperatura de batería es distinta de la del procesador.

## Lectura del informe

- `comparison.goal_met` exige que las **30 consultas nuevas** de V35 tarden **menos de 1.000 ms cada una** tanto en el motor como en el recorrido completo de la API de Studio. Incluye la consulta de intención, envío del trabajo y lectura de la respuesta. Excluye la carga inicial y el dibujo de la interfaz. Se utiliza un reloj que cuenta la suspensión. El sondeo puede sumar tiempo.
- El criterio incluye igualdad de respuestas, controles correctos, grupo verificado de tres CPU, ausencia de aciertos de caché en las consultas nuevas y confirmación manual de pantalla apagada. El programa no puede comprobar eléctricamente la pantalla. La marca `passed` indica integridad funcional de la prueba, sin certificar la velocidad.
- Las sesiones usan entornos aislados, sin proveedores externos ni acciones. Se registran cuatro consultas de arranque en cada sesión, 20 variantes cortas compatibles con V34, 10 consultas variadas y 16 repeticiones adicionales en V35. Las repeticiones se excluyen de la meta. El orden de las sesiones en el móvil y la temperatura pueden afectar la comparación.
- `comparison.v35.wall_ms` incluye mediana, percentil 95, máximo y número por debajo de un segundo. `engine_ms` aísla el motor. `by_case`, `original_20`, `additional_10` y `full_bilingual` permiten localizar el trabajo lento. La primera invocación tras abrir cada sesión aparece en `inicio`.
- Las traducciones se comparan completas. Si una comparación se resolvió mediante límites, se coteja toda la respuesta salvo la línea final que identifica el cálculo realizado. El informe diferencia igualdad exacta de salida de igualdad de respuesta y conserva huellas de las consultas de ensayo. No guarda textos privados, credenciales ni historiales.
- `eco35` lee la capacidad o, cuando falta, la frecuencia máxima de fábrica, y restringe únicamente el proceso de prueba. El monitor registra la afinidad efectiva y el núcleo observado en muestras del trabajador Rust. Si el sistema no permite identificar tres CPU pequeñas o cambia la máscara, la meta queda sin certificar. La descarga de batería, cuando hay muestras suficientes, corresponde al teléfono completo.

## Implementación

El motor mantiene los modelos y el vocabulario de V34. Rust comprueba el decodificador Marian original y la variante creada en memoria. El adaptador de ONNX Runtime entrega las 512 componentes previas a la proyección. Rust calcula el producto punto sobre 65.000 candidatos, excluyendo el token de relleno como en V34. Usa instrucciones ARM64 dotprod cuando están disponibles y AVX2 en el laboratorio x86. La primera pasada entera descarta únicamente intervalos separados. Cada candidato restante se recalcula con la entrada original. Si el redondeo puede cambiar el ganador, vuelve a ejecutar el grafo original para la frase completa. Si la CPU no admite estas instrucciones, usa el decodificador original.

En comparaciones aptas, el aporte de la traducción al resultado ya estaba acotado por V34. Solo se omite cuando el intervalo completo queda a un mismo lado del umbral. Se preservan las verificaciones de datos y se identifica la ruta aplicada en Studio. Las peticiones explícitas de traducción siguen generando la frase completa. Los contadores de inferencia registran tokens verificados, candidatos recalculados, reintentos y decisiones por límites. Python coordina y mide la prueba. El motor, el cálculo optimizado y la selección de CPU están en Rust.

## Reproducción técnica

El directorio `codigo` contiene el árbol de fuentes y su manifiesto SHA-256. `scripts/build35.sh` compila los ejecutables con Rust, NDK r27d y el AAR comprobado de ONNX Runtime. El plan de edición ONNX ya va incluido en el motor. Se puede reproducir fuera del teléfono con `scripts/head35.py`, ONNX 1.24 y NumPy. `tests/test_termux35.py` verifica el criterio del informe. `examples/parity35.rs`, `tests/nx_parity35.jsonl` y `tests/nx_parity35.py` permiten contrastar la salida con otro motor. La prueba alternada se ejecuta con `tests/nx_measure35.py --alternate`, los dos binarios de Linux y el directorio de modelos en tres CPU permitidas.

`pruebas.json` resume las verificaciones previas al empaquetado. La coincidencia con V34 en este banco no demuestra precisión universal. La emulación ARM64 valida funcionalidad. La velocidad física con la pantalla apagada requiere el informe del teléfono.

## Resultados antes de probar en el móvil

Tiempos completos de Studio con modelos ya cargados en tres CPU virtuales de Linux x86_64. La primera prueba usa 30 consultas distintas. La alternada usa 20 variantes en dos vueltas. No se observaron aciertos de caché en las mediciones de la tabla.

| Prueba | Motor | Menos de 1 s | Mediana | P95 | Máximo |
| --- | --- | --- | --- | --- | --- |
| 30 nuevas | V34 | 23 de 30 | 619,5 ms | 1.386 ms | 1.648 ms |
| 30 nuevas | V35 | 30 de 30 | 166 ms | 587 ms | 594 ms |
| Alternada | V34 | 36 de 40 | 602 ms | 1.041 ms | 1.176 ms |
| Alternada | V35 | 40 de 40 | 169 ms | 352 ms | 486 ms |

La primera carga todavía supera el segundo. Las tres consultas que activaron distintos modelos en V35 tardaron 1.275, 3.838 y 2.581 ms respectivamente. En las 30 consultas nuevas coincidieron las 30 respuestas. Ocho indicaron un método distinto. En la comprobación directa coincidieron 33 traducciones y 88 decisiones de comparación con sus alertas.

El binario de Android completó 30 de 30 controles en una ejecución aislada de QEMU. En una pasada simultánea con otros procesos de prueba agotó el límite de 120 segundos en el caso de variantes de nombres. Se repitió sin carga concurrente, con el mismo binario y el mismo límite. En pruebas separadas se verificó que ARM64 ejecutó la ruta de producto punto y una comparación por límites. Los tiempos de emulación no predicen la latencia del teléfono.
