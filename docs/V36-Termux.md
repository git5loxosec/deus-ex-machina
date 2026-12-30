# DEM V36 · Prueba de rendimiento local en Termux ARM64

La meta es que las 30 consultas nuevas tarden **menos de 750 ms cada una** con los modelos ya cargados, tres núcleos de bajo consumo y la pantalla apagada. La prueba incluye el motor V36 y el ejecutable original de V35 para comprobar cada respuesta. Funciona sin conexión, no necesita root ni ADB y deja intactos tus proyectos.

## Cómo iniciar la prueba

1. Abre **DEM36.zip** con Termux y elige **Open directory**. Si se guardó en las descargas de Android, también puedes usar esa carpeta.
2. Conserva **DEM29.zip** en Descargas, en `~/downloads` o en tu carpeta personal. De ahí salen la biblioteca de inferencia y los doce recursos de los modelos. El lanzador comprueba todos los archivos con SHA-256. No necesitas DEM35.zip por separado.
3. Usa Termux ARM64 con Python 3.11 o posterior, unzip, el paquete termux-api y la aplicación Termux:API. Deja unos 780 MB libres, desconecta el cargador y mantén Termux visible durante la preparación.

Desde la carpeta donde está DEM36.zip ejecuta lo siguiente.

```bash
unzip -p DEM36.zip probar.sh | bash
```

Para verificar los archivos sin ejecutar los motores puedes usar `unzip -p DEM36.zip probar.sh | bash -s -- --check`. El programa extrae los motores en una carpeta temporal privada de Termux. La elimina al terminar normalmente.

## Con la pantalla apagada

1. Si ya tienes un bloqueo de suspensión activo, pulsa **Enter** para conservarlo. Si necesitas uno temporal, escribe **s** y pulsa Enter. Puede aumentar el consumo.
2. Cuando lo pida la prueba, pulsa **Enter** y espera hasta ver **AHORA**. En ese momento apaga la pantalla con el botón lateral. Las dos sesiones avanzan solas. Las preguntas no caducan.
3. Vuelve al sentir la vibración. Si no vibra, revisa el estado al cabo de cuatro minutos. Confirma con **s** y Enter solo si la pantalla permaneció apagada hasta que terminaron ambas sesiones. Si encendiste la pantalla antes o tienes dudas, pulsa Enter sin escribir nada.
4. Conserva el archivo **DEM-Android-V36-XXXXXXXX.json**. Verás la ruta en Termux. Se guarda en `/sdcard/Download` o en la carpeta personal de Termux si Android impide escribir allí.

Puedes interrumpir con Ctrl+C. Se conserva el último informe guardado. Si Android termina el proceso a la fuerza, revisa el bloqueo de suspensión en la notificación de Termux. El ensayo comprueba la temperatura de la batería antes de cargar los modelos y se detiene si pierde el sensor o si la lectura alcanza 43 °C.

## Cómo leer el resultado

- `comparison.goal_met` exige 30 de 30 tiempos válidos por debajo del límite, tanto en el motor como de extremo a extremo. También exige que coincidan las respuestas y sus explicaciones con V35, que no se reutilicen resultados en las consultas nuevas, que se hayan verificado los tres núcleos y que confirmes la pantalla apagada. Un valor de 750 ms queda fuera. El campo `passed` indica que pasaron los controles funcionales.
- `comparison.v36.wall_ms` mide desde el inicio de la solicitud de intención hasta recibir y decodificar el resultado de Studio. Incluye la comunicación local y las esperas. Usa el reloj de arranque, que incluye las suspensiones, si está disponible. El ensayo usa la API local sin navegador. No mide el dibujo en pantalla, la voz, proveedores en red ni el tiempo de tareas arbitrarias.
- `comparison.missed` muestra los números de las consultas que incumplen el objetivo. En la fase `nuevas`, `previous_hotspots` identifica la 9, la 15 y la 30, que excedieron 750 ms en la prueba anterior. Se mantienen el orden y los textos del banco de V35.
- `inicio` contiene cuatro controles de carga y calentamiento. `nuevas` contiene treinta consultas distintas. `repetidas` comprueba por separado 16 usos de memoria. El inicio en frío puede tardar varios segundos. Las repeticiones y el calentamiento quedan fuera de la meta.
- `three_cpus` verifica la afinidad medida y la selección basada en capacidad o frecuencia máxima. Si Android impide restringir el proceso, se avisa y se continúa sin certificar los tres núcleos. El estado de la pantalla se confirma manualmente.

## Cambios en Rust

La segunda etapa del comparador evalúa en paralelo las dos direcciones de ALBETO y emplea un tercer hilo para los dos cálculos inversos más ligeros. Mantiene los modelos, todos los votos requeridos y las reglas de roles, cantidades y nombres. La carga de Marian puede solapar el codificador, el decodificador y el vocabulario. En ARM64 con dotprod, una sola lectura del segmento de entrada alimenta cuatro filas del vocabulario. Se conservan los 65.000 candidatos, el refinamiento y el recurso al grafo completo ante una decisión ambigua.

Studio puede pedir una espera breve para consultas locales. Rust devuelve el resultado ya guardado si está disponible. Al vencer la espera de 1.200 ms, Studio sigue la misma tarea. Esta espera no recorta la medición ni cambia el límite de 750 ms. Ambas versiones del ensayo usan la notificación de finalización cuando hace falta. Esto evita añadir pausas artificiales a la referencia. Los tiempos de V35 en este ensayo pueden diferir de los del diagnóstico anterior.

El informe desglosa `wall_ms`, `engine_ms`, la ruta de entrega y los tiempos de cada etapa instrumentada en microsegundos. Esos contadores pueden solaparse y no deben sumarse para calcular el tiempo total. La afinidad y la inferencia residen en Rust con ONNX Runtime. Bash prepara la carpeta, Python mide las sesiones y JavaScript muestra las respuestas de Studio.

## Evidencia y reproducción

El archivo `pruebas.json` contiene los resultados de laboratorio, las plataformas y las huellas de los ejecutables. La emulación de ARM64 sirve para verificar el funcionamiento. La velocidad con la pantalla apagada solo se puede confirmar con el informe del teléfono. La coincidencia con V35 se refiere a los casos comprobados.

En `codigo/` están las fuentes y su manifiesto `SHA256SUMS.txt`. El script `scripts/build36.sh` usa Rust 1.101.0, el destino aarch64-linux-android, NDK r27d y el AAR de ONNX Runtime 1.23.2. `scripts/package36.py` requiere como referencia el ZIP original verificado de V35 para reproducir el paquete. Las pruebas complementarias se encuentran en `tests/nx_measure36.py`, `tests/nx_parity36.py`, `tests/nx_browser36.py` y `tests/test_termux36.py`.
