# DEM V33 · Diagnóstico ARM64 de Studio

Revisión experimental de DEM 2.0.0, compilada para Termux ARM64 sin root. Conserva los ZIP DEM29.zip y DEM33.zip juntos en Descargas. Necesitas Python, unzip y Termux:API con la consulta de batería operativa. Reserva 700 MB en el directorio personal de Termux. El diagnóstico trabaja en una carpeta temporal, con proveedor local y sin abrir tus proyectos. No instala ni sustituye la versión habitual.

```bash
cd /sdcard/Download && unzip -p DEM33.zip probar.sh | bash
```

Para validar los archivos sin lanzar el motor, añade `-s -- --check` al comando bash. El paquete reutiliza la biblioteca ONNX Runtime y doce recursos de DEM29.zip. El manifiesto comprueba sus huellas, las del nuevo motor y las del programa de prueba.

## Prueba física

Si ya usas Wake Lock en Termux, pulsa Enter para conservarlo. Para pedir a DEM que lo gestione durante el trabajo, escribe s y pulsa Enter. El bloqueo puede aumentar el consumo. La aplicación comparte ese bloqueo entre sesiones. Evita solicitar otro durante la prueba. DEM intenta liberarlo tras 12 segundos de inactividad y al cerrar normalmente. Si se fuerza el cierre, comprueba el estado en la notificación de Termux.

1. Deja Termux visible durante la carga inicial y los primeros 45 segundos de medición.
2. Pulsa Enter cuando la prueba lo pida. Espera a que se muestre AHORA antes de pulsar Inicio. Mantén la pantalla encendida y vuelve después de 70 segundos.
3. Pulsa Enter y espera el siguiente AHORA. Bloquea el teléfono durante 3 minutos y 30 segundos. La ventana de carga es de 180 segundos, con un margen para los cambios de estado y el último ciclo.
4. Vuelve a Termux y pulsa Enter para medir la recuperación durante 45 segundos. Espera a que aparezca la ruta de DEM-Android-V33-XXXXXXXX.json.

Las pausas para responder no caducan. Si Termux queda suspendido, una fase puede durar más. Las etiquetas de pantalla son manuales. Las vibraciones son opcionales y funcionan solo si el sistema las permite. El JSON conserva los ciclos completados, tiempos de motor y petición, muestras de CPU si son accesibles, memoria residente observada y contadores nativos. La mediana, el percentil 95 por rango superior y el máximo se calculan por operación. Los controles de transición para reactivar el bloqueo se separan de los tiempos de fase. El informe es un autoinforme local sin atestación.

## Implementación

- El proceso de Studio usa un único motor en el hilo dem-es. Rust consulta la afinidad permitida al proceso y las capacidades de CPU. Si hay al menos dos núcleos con un 72 % o más de la capacidad máxima disponible, prefiere ese grupo. Con datos insuficientes usa el conjunto permitido. Revisa antes de cada trabajo y cada 400 ms en trabajos largos. El observador duerme entre trabajos. El sistema puede volver a restringir la CPU.
- El traductor puede arrancar sin cargar el comparador. Cada recurso utilizado se verifica con SHA-256. Se mantienen las comprobaciones de números, roles, literales y veredictos. No hay caché de respuestas. Los modelos se liberan tras unos 180 segundos sin actividad o desde los 24 segundos si se detecta escasez de RAM en Android. Esto puede requerir recargar los modelos al volver.
- En Android la afinidad se activa de forma predeterminada. DEM_NX_AFFINITY=0 la desactiva. DEM_NX_WAKE=1 permite solicitar el bloqueo y DEM_NX_THERMAL=1 activa la consulta de temperatura de batería por Termux:API. Ambas últimas opciones requieren activación expresa en el entorno del servidor. El diagnóstico activa la medición y pregunta por el bloqueo. El motor detiene nuevas inferencias cuando detecta una lectura de 43 °C o superior o no puede obtener una lectura válida tras reintentar. Las muestras se renuevan durante la actividad. La temperatura de batería no indica la temperatura de cada núcleo.
- El estado se expone en nx_mobile de la ruta autenticada /api/info. Python dirige los casos de prueba y guarda el informe. La gestión de CPU, carga, memoria, suspensión y lectura térmica está en Rust. No se requieren ADB ni cambios globales en Android.

## Reproducción

La carpeta codigo contiene las fuentes. DEM-V30-a-V33.patch se aplica únicamente a la carpeta codigo original de DEM30-mini.zip. Para reconstruir el ejecutable en Linux x86_64, usa Rust 1.101.0 con el destino aarch64-linux-android, NDK r27d y el AAR oficial com.microsoft.onnxruntime:onnxruntime-android:1.23.2. Define ANDROID_NDK_HOME y NX_ORT_AAR con rutas absolutas y ejecuta bash scripts/build33.sh desde codigo. El binario del ZIP tiene soporte para páginas de 16 KiB y necesita libonnxruntime.so. Se mantiene la versión de aplicación 2.0.0. El diagnóstico exige además la revisión interna 33.

## Resultados previos a la prueba física

Pasaron 230 pruebas de aplicación y dos de integración con el motor bilingüe, 222 y dos sin esa característica, y 23 de biblioteca y 18 del ejecutable auxiliar. Hay casos compartidos. El binario Android pasó 30 de 30 controles en QEMU con Bionic y un verificador Linux. Se usaron lecturas simuladas para probar el bloqueo y el corte por temperatura. La emulación no mide el rendimiento ni la autonomía del teléfono.

En Linux x86_64 se abrieron ocho procesos por versión alternando V30 y V33 con los mismos archivos, usando como primera tarea la traducción de «La casa es roja.». La mediana de tiempo interno pasó de 2586,5 a 1290 ms y la memoria residente observada al terminar esa petición pasó de 719150 a 469916 KiB. La primera serie coincidió con otras pruebas. La caché del sistema operativo no se vació. El beneficio corresponde al arranque para traducir. Cuando se cargaron todos los modelos en los controles mixtos, los máximos observados fueron similares. No se ha validado aún el rendimiento de V33 con la pantalla apagada en el dispositivo real.
