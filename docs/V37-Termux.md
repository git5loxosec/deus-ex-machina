# DEM V37 · Comparación automática en Termux ARM64

V37 es una candidata experimental. El ZIP incluye los motores de V37 y V36, el lanzador ARM64, el código fuente y la evidencia de laboratorio en `pruebas.json`. El diagnóstico usa proyectos temporales sin proveedores externos. Al terminar, conserva solo el informe local de la prueba. Tus proyectos y tu instalación de DEM quedan intactos.

## Un comando para las dos rondas

Conserva `DEM29.zip` en Descargas, en `~/downloads` o en tu carpeta personal de Termux. Así se reutilizan ONNX Runtime y los doce recursos verificados sin descargar otra vez los modelos. Si Android ofrece **Abrir con**, elige **Termux → Open directory**. En la carpeta de `DEM37.zip` ejecuta el comando siguiente.

```bash
unzip -p DEM37.zip probar.sh | bash
```

La prueba normal funciona sin preguntas. Empieza y termina por su cuenta. Primero ejecuta V36 y V37. En la segunda ronda invierte el orden para reducir el efecto del calentamiento. Cada sesión arranca un proceso con memoria independiente. El informe presenta por separado las cuatro consultas de inicio por sesión, las 30 consultas nuevas de cada ronda y las 16 repetidas de cada sesión de V37. En total son 168 controles. Las dos rondas usan el mismo conjunto de 30 consultas distintas.

El diagnóstico requiere Termux ARM64 sin root, Python 3.11 o posterior, unzip, el paquete termux-api, la aplicación Termux:API y unos 780 MB libres. Se puede revisar la integridad sin ejecutar los motores con `unzip -p DEM37.zip probar.sh | bash -s -- --check`.

## Una comprobación opcional con la pantalla apagada

Solo cuando haga falta medir el efecto físico de Android, elige este modo en lugar del anterior. No necesitas hacer ambas pruebas.

```bash
unzip -p DEM37.zip probar.sh | bash -s -- --pantalla
```

Espera **AHORA**. Apaga la pantalla con el botón lateral en los 15 segundos siguientes. El proceso continúa durante las cuatro sesiones. Cuando termine intentará avisar con una vibración, si Termux:API lo permite. El informe se guarda antes de la única pregunta final. Si la pantalla permaneció apagada durante las sesiones, confirma con `s` y Enter. Si la pantalla se encendió o no estás seguro, pulsa Enter. La medición de pantalla apagada requiere tu confirmación y se identifica como manual.

El bloqueo de suspensión queda desactivado por defecto en el ensayo. Si ya usas uno, conserva el comando tal cual. Solamente si quieres solicitar un bloqueo temporal y no tienes uno activo, añade `--wake` después de `--pantalla`. Puede aumentar el consumo. El ensayo no ajusta los permisos, el ahorro de batería ni la configuración de Android. Para medir descarga, usa el teléfono sin cargador.

## Qué significa el resultado

Busca `DEM-Android-V37-*.json` en Descargas o en la ruta que imprime Termux. El programa guarda avances de forma atómica. Un informe interrumpido con `complete=false` es parcial. No se envía a ningún servicio. No contiene claves de Studio ni el historial de tus proyectos.

- `controls_ok` requiere respuestas, explicaciones y consultas coincidentes, resultados esperados, repeticiones estables y cierre normal de los motores.
- `comparison.goal_met` exige además que las 60 mediciones nuevas de V37 queden por debajo de **500 ms** tanto en el motor como de extremo a extremo, sin reutilización detectada, con tres CPU pequeñas verificadas en las dos versiones y la pantalla apagada confirmada manualmente. El arranque y las repeticiones se informan aparte. `all_under_750` conserva el umbral anterior.
- `wall_ms` mide desde el envío de la intención hasta recibir la respuesta en Studio local. Incluye las esperas del sistema. `engine_ms` mide el trabajo comunicado por el motor. La espera de entrega directa de 1.200 ms no recorta el tiempo registrado. Los contadores de etapas pueden solaparse.
- La selección de CPU se basa en capacidades o frecuencias máximas disponibles. Si Android impide la restricción se mantienen las comprobaciones funcionales y la meta queda sin confirmar. Si falta la temperatura antes de empezar o la batería alcanza 43 °C en los controles, el ensayo se detiene. Si el sistema suspende o cierra Termux, el informe puede quedar incompleto.
- La igualdad con V36 mide regresiones en los casos evaluados. No estima la precisión en lenguaje libre. Las latencias Linux y la emulación ARM64 no predicen la latencia de los núcleos pequeños del teléfono.

## Qué se comprobó antes de empaquetar

En Linux x86-64 con afinidad de tres CPU se alternaron las versiones en tres ejecuciones. Se usaron 21 consultas distintas, con dos pasadas por ejecución y por versión. La carga de fondo fue variable. Las 126 respuestas de V37 coincidieron con las de V36, incluidas las explicaciones.

| Tiempo de extremo a extremo con modelos cargados | V36 | V37 |
|---|---:|---:|
| Mediana de las 126 mediciones | 230,5 ms | 179,8 ms |
| Mediana de las 60 traducciones | 159,4 ms | 109,8 ms |
| Percentil 95 de las 126 mediciones | 621,4 ms | 623,0 ms |
| Máximo de las 126 mediciones | 1.095,6 ms | 1.122,5 ms |
| Mediciones por debajo de 500 ms | 111 de 126 | 116 de 126 |

La mediana general bajó un 22 % y la de traducción un 31 %. El percentil 95 quedó prácticamente igual y el máximo aumentó. Las diez consultas de V37 que alcanzaron o superaron 500 ms correspondieron a comparaciones. La primera carga de los modelos puede tardar varios segundos. En la prueba sostenida con tres CPU se completaron 21 ciclos de 30 consultas en 132,5 segundos, sin cambios en las respuestas.

El ejecutable Android ARM64 pasó 30 controles de Studio en emulación. Otras 34 respuestas, cuatro de inicio y 30 con los modelos cargados, coincidieron con las huellas del informe de V36 en el teléfono. El objetivo físico de V37 sigue pendiente de medición.

## Qué cambia en Rust

El decodificador de Marian recorre los 65.000 candidatos en bloques contiguos. Con tres CPU puede usar dos ayudantes en una traducción o uno compartido entre dos frases procesadas a la vez. Se restaura el umbral global y el orden original antes del cálculo de precisión completa. Si existe ambigüedad se usa el grafo completo. La transformación del grafo reutiliza su propio búfer y verifica las huellas antes y después. Para comparaciones breves compatibles, la primera carga de los clasificadores y de sus tokenizadores se solapa.

El tiempo de proyección, la carga paralela y el número de bloques quedan registrados en los contadores. El motor limita los cálculos según las CPU permitidas. Para aislar cada cambio en el laboratorio se puede usar `DEM_NX_PROJECTION_SERIAL=1`, `DEM_NX_DOT4=1` en ARM64 o `DEM_NX_COLD_SERIAL=1`. El ensayo de Termux limpia las variables externas para que la comparación sea reproducible.

## Reproducción en laboratorio

Los scripts de desarrollo están en `codigo/`. `scripts/build37.sh` compila el ejecutable y el lanzador con Rust 1.101.0, NDK r27d y ONNX Runtime 1.23.2. `tests/test_termux37.py` comprueba el protocolo. `tests/nx_batch37.py` reproduce las cuatro sesiones en Linux. `tests/nx_measure37.py --alternate` compara cada caso en ambos órdenes y `tests/nx_soak37.py` comprueba una, dos y tres CPU y la estabilidad sostenida. Los tres requieren los ejecutables Linux V36 y V37 y la carpeta de modelos, con afinidad inicial de tres CPU. Los verificadores de integridad se incluyen en `SHA256SUMS` y `codigo/SHA256SUMS.txt`.
