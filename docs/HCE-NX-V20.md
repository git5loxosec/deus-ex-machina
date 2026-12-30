# DEM HCE-NX V20 · Verificación selectiva

El modo local compara dos frases. En español primero calcula la diferencia entre los logits de equivalencia y diferencia de mBERT. Con valor absoluto inferior a 2,5 traduce ambas frases al inglés mediante Marian y combina los dos márgenes con igual peso. Un fallo de traducción devuelve la lectura directa con fallback. Las consultas en inglés se clasifican directamente. En Android la primera traducción carga los grafos y el tokenizador de Marian y los conserva hasta terminar el proceso.

Se eligió el menor umbral de la cuadrícula de desarrollo que igualaba la mejor exactitud con pesos iguales. El margen no es una probabilidad. La ruta no autoriza operaciones y nunca debe usarse para ejecutar una traducción. Está separada del diálogo general de Studio y de la planificación. Se mantiene el comando anterior del motor E5.

## Ejecución local

Con la característica de Cargo nx-bilingual, el ejecutable principal acepta --hce-nx-bilingual seguido de una carpeta de activos. El auxiliar usa bilingual y la misma carpeta. Ambos reciben un objeto JSON por línea en stdin. Mantener el proceso abierto evita volver a cargar los modelos. No requiere servidor, proveedor, root ni Python en Android.

```json
{"language":"es","a":"El teatro está en Madrid.","b":"El teatro está en Lima.","review_facts":true}
{"language":"es","mode":"translate","text":"Pedro llamó a Juan.","keep":["Pedro","Juan"]}
```

La interfaz nativa exige language es o en porque el identificador automático de idioma pertenece al entorno Python. La opción keep permite proteger hasta 64 cadenas. La traducción comprueba los marcadores antes de restaurar el texto. La opción review_facts devuelve answer nulo si detecta cambios de cantidades, nombres seleccionados por mayúsculas o literales protegidos. Es una heurística. Puede no detectar roles invertidos, negaciones, variantes regionales y nombres iniciales, o marcar diferencias de formato. Un resultado con requires_review necesita revisión. No usar unverified_answer para tomar decisiones. En el ensayo principal esta opción permanece desactivada.

## Activos y compilación

- Guardar dem y libonnxruntime.so oficial para arm64-v8a en un directorio privado de ejecución. Usar el nombre dem-nx-native para el auxiliar. Se requieren permisos de ejecución y una ruta accesible al enlazador. Preferir el almacenamiento interno de Termux en lugar de una carpeta de descargas.
- La carpeta de datos requiere los seis archivos de tools/nx-native/src/bilingual.json. Las huellas se comprueban antes de utilizar cada modelo. El clasificador se carga al iniciar el servicio. No se descarga nada durante la ejecución.
- Usar NDK r27d, Rust 1.101.0 con aarch64-linux-android, fuentes Cargo disponibles localmente y onnxruntime-android 1.23.2 AAR. Definir ANDROID_NDK_HOME, NX_ORT_AAR y NX_NATIVE_BUILD_DIR. Ejecutar bash scripts/nx_build20.sh. El binario con esta característica necesita la biblioteca ORT incluso en otras rutas. La compilación predeterminada sigue sin esa dependencia.
- Para volver a generar los activos en Linux usar las dependencias de V19, onnx 1.19.1 y los pesos verificados descritos en docs/HCE-NX-V19.md. Con la carpeta OUT creada ejecutar desde la raíz los cuatro pasos siguientes. Si una conversión distinta cambia un hash, no sustituir el manifiesto sin repetir la validación.

```sh
python3 tests/nx_offline19.py scripts/nx20_export.py . "$ASSETS19" "$OUT"
python3 tests/nx_offline19.py scripts/nx20_quant.py "$OUT"
python3 tests/nx_offline19.py scripts/nx20_prepare.py "$ASSETS19" "$OUT"
python3 scripts/nx20_digest.py "$OUT" | diff - tools/nx-native/src/bilingual.json
```

La versión de referencia se activa con scripts/hce-local.py bilingual --assets ASSETS19 --mode selective. Permite detectar el idioma. El modelo nativo cuantizado puede dar márgenes y decisiones distintas. No intercambiar sus mediciones. Mantener el glosario y los archivos originales como referencia.

## Pruebas

```sh
python3 tests/nx_offline19.py tests/nx_bench20.py "$ASSETS19"
python3 tests/nx_offline19.py tests/nx_native20.py "$AUXILIAR_LINUX" "$OUT" "$ASSETS19/es.parquet"
```

La muestra de 300 pares PAWS-X ya se utilizó. Queda disponible para regresión. No contiene índices de pruebas anteriores ni pares de validación, incluso si se invierte el orden. Los pesos públicos se ajustaron en este dominio. No se puede auditar toda su exposición a ejemplos. El resultado mide equivalencia de significado, no comprensión global. Cada fallo cuenta contra el total.

En un dispositivo físico, scripts/nx_android20_check.sh recibe el directorio de ejecución y el directorio de activos. El control de plataforma exige ARM64, getprop y usuario sin root. Comprobar los resultados de tests/nx_android20.jsonl. Registrar por separado arranque en frío, caliente, RSS, temperatura y batería. QEMU en Linux no sustituye estas mediciones. El objetivo de los controles de consola incluye comprobar el enrutamiento aun en casos de clasificación incorrecta. La opción de revisión evita aceptar automáticamente dos falsos positivos de nombres y cantidades.
