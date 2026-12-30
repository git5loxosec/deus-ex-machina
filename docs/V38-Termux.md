# DEM V38 · Prueba automática en Android

El paquete de prueba de DEM incluye los motores ARM64 de V38 y V37, el lanzador para tres núcleos, el código Rust, las pruebas y los resultados del laboratorio en `pruebas.json`. Ejecuta Studio local con proyectos temporales aislados. No reemplaza tu instalación, cambia ajustes ni envía consultas a servicios externos.

## Cómo probarlo en Termux

Conserva `DEM29.zip` en Descargas o en tu carpeta personal de Termux. Reutilizamos su biblioteca ONNX Runtime y 12 archivos de modelos para evitar otra descarga de más de 400 MB. El lanzador comprueba los archivos con SHA-256. Usa Android ARM64 con Termux sin root, Python 3.11 o posterior, unzip, el paquete termux-api y la aplicación Termux:API. Deja al menos 780 MB libres. Abre `DEM38.zip` con **Termux → Open directory** o entra en la carpeta donde lo descargaste.

```bash
unzip -p DEM38.zip probar.sh | bash -s -- --auto
```

Mantén Termux visible hasta **AHORA**. Tienes 15 segundos para apagar la pantalla con el botón lateral. Déjala apagada hasta la vibración final si está disponible. No hay que pulsar Enter entre fases. El informe `DEM-Android-V38-*.json` se guarda en Descargas o, si falta permiso, en la carpeta personal de Termux. El lanzador imprime la ruta y guarda los avances. Si interrumpes la prueba, `complete=false` señala que está incompleta.

El lanzador intenta leer el estado de la pantalla con los permisos existentes. Se exigen 14 muestras en OFF para marcarla como apagada por muestreo. Las lecturas se realizan al comienzo de cada fase y al final de cada sesión. Los intervalos entre lecturas no se vigilan. Si Android oculta el estado, el modo automático registra los resultados con la pantalla sin confirmar. Un estado observado distinto de OFF impide certificar la meta.

- Para permitir una única confirmación manual al final cuando no haya datos del sistema, omite `-s -- --auto`. Solo responde `s` si mantuviste la pantalla apagada. Las sesiones se habrán guardado antes de la pregunta.
- Para pedir un bloqueo de suspensión temporal añade `--wake` después de `--auto` únicamente si aún no tienes uno. Puede aumentar el consumo. La prueba predeterminada no pide ni libera bloqueos. Se detiene si no consigue verificar la temperatura o alcanza 43 °C.
- Para comprobar solo los archivos, sustituye `--auto` por `--check`. La opción `--sin-pantalla` omite el aviso y la comprobación de pantalla.

## Cómo interpretar el resultado

Las dos rondas invierten el orden de las versiones. Las cuatro sesiones ejecutan cuatro consultas de arranque y 30 nuevas cada una. Las dos de V38 añaden 16 repeticiones por sesión. El total es de 168 controles.

- `passed` evalúa las respuestas, su estabilidad y el cierre normal de las sesiones. Las 60 respuestas nuevas de V38 deben coincidir con las de V37, incluidas las explicaciones, en este conjunto de 30 entradas distintas.
- `comparison.goal_met` exige también que cada una de las 60 mediciones quede por debajo de 500 ms en el motor y de extremo a extremo, sin reutilización detectada, con tres CPU de bajo consumo verificadas y evidencia de pantalla apagada. `screen_status` distingue las muestras del sistema, la declaración manual, la falta de confirmación y las lecturas contradictorias.
- `including_startup_met` añade las consultas iniciales y las repeticiones. Incluye `launch_to_first_ms`, el tiempo desde el lanzamiento de cada proceso de V38 hasta la entrega de su primera respuesta. La extracción, la preparación previa y el aviso para apagar la pantalla ocurren antes de lanzar el motor.
- `wall_ms` incluye la clasificación de intención, el cálculo y la entrega en Studio local. `engine_ms` recoge el tiempo del motor. `suspend_estimate_ms` estima la suspensión por diferencia de relojes. No se resta del tiempo total. No indica por sí sola que la pantalla esté apagada.
- `breakdown` separa las consultas que alcanzaron 500 ms dentro del motor de las que cruzaron el límite durante el resto de la solicitud. Las fases internas pueden solaparse.

## Cambios de Rust

El cargador puede abrir ALBETO mientras prepara los otros dos clasificadores en comparaciones breves con palabras compartidas. Con tres CPU disponibles, si el panel previo necesitó ambos órdenes, adelanta una comparación inversa. Si el resultado no hace falta, lo descarta. Se mantienen los modelos, los pesos y los votos obligatorios. Los contadores `cold_three`, `early_reverse` y `unused_reverse` registran cada uso. El ajuste de laboratorio `DEM_NX_V38_SERIAL_PANEL=1` desactiva el adelanto del cálculo inverso.

La comprobación de polaridad distingue afirmaciones alineadas con una negación simple, la presencia o ausencia de una condición y ciertos predicados opuestos. Excluye del atajo las preguntas, las citas y varias construcciones con negaciones múltiples. El resto pasa por el análisis general.

El vocabulario y los tokenizadores se interpretan a partir de los mismos bytes verificados. Cada trabajo local conserva una conexión SQLite y comprueba la identidad del archivo antes de guardar. Las transacciones inicial y final siguen separadas. En Android, la primera lectura de temperatura puede comenzar durante la apertura de Studio. El motor espera una lectura válida antes de inferir.

## Resultados de esta compilación

En las tres ejecuciones en Linux x86-64 pasaron los 168 controles por ejecución y las 60 salidas nuevas de V38 coincidieron con las de V37. La tabla recoge el tiempo completo en milisegundos. La última columna mide desde que se lanza el proceso hasta la primera respuesta en cada sesión. Las otras columnas se miden con los modelos cargados. Las CPU son virtuales y comparten el servidor. La clasificación de carga solo describe las tareas de DEM concurrentes. Estos tiempos no certifican el objetivo de Android.

| Condición | Motor | Menos de 500 ms | Mediana | P95 | Máximo | Primeras respuestas |
|---|---|---:|---:|---:|---:|---:|
| Carga simultánea, CPU 0–2 | V37 | 35/60 | 395,9 | 2099,2 | 2352,2 | 16785,7 y 4031,5 |
| Carga simultánea, CPU 0–2 | V38 | 39/60 | 395,1 | 1563,5 | 2575,6 | 11902,5 y 5431,5 |
| Carga simultánea, CPU 6–8 | V37 | 60/60 | 71,7 | 201,4 | 330,2 | 2079,9 y 633,6 |
| Carga simultánea, CPU 6–8 | V38 | 60/60 | 59,2 | 304,5 | 481,7 | 2991,3 y 902,3 |
| Sin otras pruebas de DEM, CPU 6–8 | V37 | 60/60 | 60,1 | 187,8 | 312,3 | 1214,8 y 810,5 |
| Sin otras pruebas de DEM, CPU 6–8 | V38 | 60/60 | 60,6 | 174,2 | 218,4 | 631,1 y 899,0 |

En otra prueba se alternaron las versiones consulta por consulta, sin reutilizar traducciones ni puntuaciones de pares. Hubo 126 coincidencias entre motores. V37 registró 126 de 126 por debajo de 500 ms, con mediana de 70,7 ms, p95 de 177,9 ms y máximo de 289,3 ms. V38 registró 126 de 126 por debajo de 500 ms, con mediana de 62,5 ms, p95 de 160,0 ms y máximo de 305,3 ms. Los datos detallados están en `pruebas.json`.

En la comparación de 170 entradas se conservaron 165 resultados y se comprobaron cinco correcciones de diferencias que V37 consideraba equivalencias. La prueba dirigida de español pasó de 14 a 42 aciertos en 42 evaluaciones. El conjunto fue diseñado para comprobar esas diferencias. La precisión fuera de estos casos sigue sin determinarse.

En emulación ARM64 se cotejaron 34 respuestas completas con el informe anterior de Android. Las 34 coincidieron. El clasificador ARM64 también reconoció 38 contrastes, sin acciones externas. La comprobación del límite térmico y de los grupos de CPU utilizó lecturas simuladas. La prueba física de V38 con la pantalla apagada sigue pendiente.

## Reproducción

En `codigo/`, el script `scripts/build38.sh` usa Rust 1.101.0, Android NDK r27d y ONNX Runtime 1.23.2. `tests/test_termux38.py` prueba el diagnóstico. `tests/nx_parity38.py` recibe los ejecutables de ejemplo `parity35` de V37 y V38 y la carpeta de modelos para comprobar 170 entradas y los contrastes de español. Las etiquetas de los contrastes son manuales y están dirigidas a las diferencias que se corrigieron. No estiman la precisión general.

En Linux con afinidad limitada a tres CPU, `tests/nx_batch38.py` reproduce las cuatro sesiones con V37, V38 y la carpeta de modelos. `tests/nx_measure38.py --alternate` intercala ambas versiones. `tests/nx_soak38.py` comprueba el comportamiento con una, dos y tres CPU. Las mediciones Linux no certifican velocidad ni consumo en el teléfono.
