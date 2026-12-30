# DEM V39b · Studio local para Termux

El paquete incorpora el ejecutable de Android ARM64, las fuentes, las pruebas y la referencia V38. Funciona con el archivo DEM29.zip que ya usaste para V39. De ahí toma la biblioteca ONNX Runtime y los doce recursos originales, sin volver a descargarlos. No publica ninguna versión ni cambia una instalación anterior de DEM.

## Abrir Studio

Guarda DEM39b.zip en Descargas y conserva DEM29.zip en Descargas o en tu carpeta personal de Termux. Usa Android ARM64 sin root, Termux con acceso a Descargas, el paquete termux-api y el complemento Termux:API, unzip y al menos 780 MB libres.

```bash
cd /sdcard/Download && unzip -p DEM39b.zip iniciar.sh | bash
```

La primera vez verifica los archivos y crea ~/DEM39b. Si ya existe una carpeta diferente con ese nombre, se detiene para conservarla. Los proyectos de esta copia quedan en ~/DEM39b/datos. No importa los de una instalación anterior. El servidor escucha en el teléfono y envía al navegador el enlace privado de la sesión. Si el navegador no abre, toca el enlace en Termux. Para cerrar usa Ctrl+C en la sesión de Termux. Al volver a entrar basta con ejecutar

```bash
bash ~/DEM39b/abrir.sh
```

Prueba «Traduce al inglés: La casa es roja.» o «Compara “El niño duerme.” y “El niño descansa.”». Esta configuración usa procesamiento local para las funciones compatibles. Deja desactivados los proveedores de pago. No incluye un modelo generativo general nuevo. Studio se adapta a las CPU que Android permita. La restricción a tres CPU corresponde al diagnóstico controlado.

## Arranque y verificación

El lector Rust reconstruye directamente el grafo de ORT a partir del decodificador original. Al leerlo obtiene los pesos y sesgos de salida y verifica el SHA-256. Evita materializar y recorrer otra copia intermedia de unos 60 MB en la ruta directa. El grafo optimizado conserva sus 59 922 608 bytes. Se mantienen las 65 000 opciones de salida y el mecanismo de respaldo del decodificador. Si el entorno rechaza ORT se usa la carga convencional con sus verificaciones. El contador decoder_direct39b permite comprobar la ruta. Los archivos conservan la revisión interna 39.

El primer uso instala los archivos en la carpeta privada de Termux. En adelante el lanzador verifica el ejecutable y la biblioteca. El motor valida cada modelo al cargarlo. El traductor empieza a prepararse al abrir Studio, sujeto al control térmico. No se envían consultas ocultas. La aplicación mantiene la memoria de cada proyecto en disco. Los modelos residentes y los resultados temporales sí pueden liberarse.

## Diagnóstico opcional

No hace falta ejecutar este paso para usar Studio. Cierra primero la sesión de Studio si quieres medir el arranque sin otras instancias. Necesitas Python 3.11 o posterior. Si Termux ya tiene un bloqueo de suspensión, omite --wake para conservarlo.

```bash
cd /sdcard/Download && unzip -p DEM39b.zip probar.sh | bash -s -- --auto --wake
```

Cuando veas **AHORA**, apaga la pantalla en los siguientes 15 segundos. Espera la vibración final si está disponible. No tienes que pulsar Enter. Con --wake se solicita un bloqueo temporal antes del aviso y se pide liberarlo al finalizar. Puede aumentar el consumo. Es un recurso compartido por Termux. Ante un cierre forzoso, revísalo en su notificación. El modo automático sin --wake deja los bloqueos existentes intactos. El diagnóstico guarda DEM-Android-V39b-*.json en Descargas o en la carpeta personal de Termux. Para verificar solo los archivos usa --check.

La primera ronda mide V39b y después V38. La segunda invierte el orden y añade un proceso con hasta 8 ms de trabajo por cada período de 16 ms en las mismas CPU durante un máximo de 240 segundos por sesión. Se conservan los controles de temperatura. Si se detectan 43 °C o más, la prueba se detiene. Si la referencia V38 agota su espera, no se repite la referencia y se continúa con V39b. Los resultados parciales se guardan sin aprobar la comparación. Los fallos de V39b, de verificación o de temperatura no se ocultan.

El informe anterior se detuvo durante la referencia V38. El único control completo fue una traducción correcta. Los 37,980 s de entrega incluyen 31,214 s de suspensión estimada. El motor registró 6,686 s. El segundo control no dejó datos suficientes para repartir su demora. La afinidad observada fue 0, 1 y 2. Android no informó del estado de la pantalla. No hubo mediciones de V39.

Ahora la espera distingue el tiempo sin suspensión del tiempo total. El límite por consulta es de 90 s del reloj monotónico y se comprueba un segundo límite de 240 s totales al reanudar. Para abrir Studio se usan 45 y 120 s. La puntuación de latencia siempre cuenta la suspensión. Se conserva la consulta pendiente en caso de error. El campo v39_progress incluye los avances aunque la referencia quede incompleta.

- complete requiere las cuatro sesiones. passed evalúa la coincidencia de resultados de los 168 controles. No expresa la precisión general.
- comparison.goal_met exige menos de 500 ms en el motor y en la entrega para las 60 consultas nuevas de V39b, sin reutilización, con correspondencia frente a la referencia, tres CPU pequeñas, carga y estado de pantalla verificados. Hay 30 entradas distintas repetidas en dos condiciones.
- comparison.including_startup_met añade ambas primeras respuestas desde el lanzamiento, todas las consultas iniciales y las repeticiones. Studio disponible y primera respuesta son tiempos diferentes.
- La pantalla se verifica con 14 lecturas OFF. Si Android impide leerla, --auto deja el estado sin confirmar. La opción --pantalla permite una confirmación manual al final, identificada como tal. Una lectura contradictoria impide validar el objetivo.

## Resultados con tres CPU de Linux

Se realizaron tres ensayos. En cada uno se probaron V39 y V39b una vez sin carga añadida y otra con un proceso concurrente. Se usaron los mismos 30 casos nuevos por sesión sin reutilizar cálculos, más cuatro consultas iniciales. Las diferencias entre sesiones también dependen del sistema anfitrión.

| Versión y condición | Mediana de inicio (ms) | Inicios <500 ms | Nuevas <500 ms | Máximo en nuevas (ms) |
|---|---:|---:|---:|---:|
| V39 sin carga añadida | 815,8 | 1/3 | 90/90 | 341,1 |
| V39b sin carga añadida | 448,0 | 3/3 | 90/90 | 283,8 |
| V39 con carga | 726,7 | 1/3 | 90/90 | 272,6 |
| V39b con carga | 415,4 | 3/3 | 90/90 | 224,1 |

Se mide el inicio desde el lanzamiento hasta la primera traducción. Las primeras comparaciones bilingüe y semántica de V39b tardaron entre 914,0 y 1594,9 ms. Cargan modelos adicionales. El objetivo estricto que incluye todas las consultas de arranque sigue pendiente.

Las 170 salidas comparadas coincidieron con V39 y se acertaron los 42 controles en español. Se superaron 232 pruebas de la aplicación Rust y 43 del módulo nativo. También pasaron 34 comprobaciones del diagnóstico y dos del lanzador. En Chromium se verificó la entrega de dos consultas y la persistencia del historial. En emulación ARM64 se verificaron seis respuestas con los seis grafos, sin recurrir al formato alternativo. La prueba del teléfono anterior no llegó a ejecutar el motor V39 y no permite validar el objetivo en Android.

## Reproducción de la verificación

Los resultados están en pruebas.json. Los tiempos corresponden a Linux x86-64 en tres CPU virtuales. La emulación de Android ARM64 solo comprueba funcionamiento. Las mediciones excluyen la instalación, y los tiempos desde el arranque incluyen el lanzamiento del proceso, el inicio de Studio y la primera traducción.

En codigo/ se pueden ejecutar tests/test_termux39.py, tests/test_real39b.py y tests/nx_browser39.py con Python. Los dos últimos necesitan el binario Linux y los modelos. El ensayo de rendimiento usa tests/bench39b.py con los dos ejecutables Linux, el ejemplo eco39 y la carpeta de modelos. Requiere afinidad a tres CPU. La equivalencia se comprueba con tests/nx_parity39.py y los ejemplos parity35 de ambas revisiones. Para comprobar también el grafo completo, exporta DEM_NX_VERIFY_GRAPH=1. Para verificar las tablas del vocabulario y los pesos de la proyección, ejecuta cargo test --locked --lib -- --ignored desde tools/nx-native con DEM_NX_ASSETS, NX_ORT_INCLUDE, NX_ORT_LIB y LD_LIBRARY_PATH definidos.

Para Android usa Rust 1.101.0 con el destino aarch64-linux-android, NDK r27d y el AAR de ONNX Runtime 1.23.2. Desde codigo/ define ANDROID_NDK_HOME y NX_ORT_AAR, luego ejecuta bash scripts/build39.sh. Se incluyen los índices y planes usados para compilar. scripts/direct39b.py permite regenerar el plan directo desde el plan original de V39 y el modelo verificado. Para volver a generar el ZIP desde una copia extraída, usa python codigo/scripts/package39.py . /ruta/DEM39.zip pruebas.json /ruta/nueva/DEM39b.zip con el paquete original de V39.
