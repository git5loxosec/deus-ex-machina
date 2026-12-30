# V18 · ensayos locales de selección y Android

Candidato experimental sobre V17. Cambia solo la instrucción de sistema de la ruta opcional de elección forzada. Dos opciones enfatizan equivalencia bidireccional, roles y dirección. Cuatro opciones destacan restricciones y negaciones. No hay herramientas ni razonamiento extendido en esa ruta. Se conservan PAL, Studio, el modo normal y los pesos. Las salidas forzadas carecen de abstención y no deben dirigir acciones.

## Evaluación

Con los cuatro Parquet fijados en tests/nx_independent_v18.py y selection.json de V17 en un directorio local, usar Python con PyArrow. El comando de selección es `python3 tests/nx_independent_v18.py DIRECTORIO freeze`. SHA-256 de selection18.json esperado `f6df353a468fd58b0718c6df69bc75a75d02db80aa4619203a600d41e643ffb8`. Se excluyen los índices anteriores y las traducciones correspondientes entre idiomas. Las etiquetas no se envían al modelo. Un error o timeout cuenta como fallo. Esta muestra ya está consumida después del informe V18.

Compilar en modo debug con Cargo offline. Lanzar el servidor local con el GGUF de V17, una ranura, 2048 de contexto y alias qwen3-4b en 127.0.0.1 puerto 8081 en un entorno sin rutas de red externas. Ejecutar `python3 tests/nx_independent_v18.py DIRECTORIO run`. El control usa el mismo generador y selección con el CLI V17, escribe en control17.json y requiere otra instancia del servidor. Para comparar usar la exactitud, no la latencia entre arquitecturas.

## Pruebas cruzadas

Usar scripts/build-android.sh con NDK r27d. El runner ARM es un ejecutable que reenvía argumentos al binario con qemu-aarch64, el cargador de Android en /system/bin/linker64 y libc, libdl, libm de Bionic en /system/lib64 dentro del sysroot. La evidencia contiene scripts y hashes. No copiar las bibliotecas del ensayo a un teléfono. El adaptador liblog se usa solo para la consola de ONNX en emulación.

- `python3 tests/nx_pal_cross_v18.py CLI_LINUX RUNNER_ARM pal.json` compara CPython y ambos ejecutables en 100 expresiones deterministas.
- `python3 tests/nx_recall_v16.py RUNNER_ARM memory.json` verifica memoria SQLite entre procesos.
- `python3 tests/hce_nx_literal.py --bin RUNNER_ARM --report literal.json` comprueba bytes y autorizaciones.
- Reservar tests/hce_nx_android_device.py para Termux físico sin root. Mantener sus comprobaciones de plataforma. No extrapolar tiempos ni consumo desde QEMU.
