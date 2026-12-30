# HCE-NX V28 · Evaluación experimental de Studio

Se aplica sobre el árbol local V27 con manifiesto SHA-256 `60a12d199abb1ea81d19f6ecfcc57909a89209a2d2e5c9366f94150ac49cbed6`. Aplicar el parche en una copia limpia, verificar con `sha256sum -c SHA256SUMS.txt` y consultar los resultados en el Estado Maestro y en `DEM-HCE-NX-Evidencia-V28.json`.

## Decisión de equivalencia

- Studio valida literales, roles y datos antes del nuevo clasificador. Reconoce abreviaturas ordinales y espacios ante el signo de porcentaje. Conserva la vía de revisión para alertas sin resolver.
- Si las dos expresiones tienen al menos cuatro palabras, el nuevo comparador ordena el par de forma estable, usa E5 y ejecuta BETO en ambos sentidos. Calcula rasgos de alineación de tokens, distancia y orden en Rust. El primer conjunto de árboles recibe 20 variables. Cuando falta margen, el segundo recibe 24, con mBERT y ALBETO en ambos sentidos. Para casos próximos a la frontera aplica traducción local al inglés con contribución limitada. La respuesta solo expresa una comparación.
- Se mantienen las vías anteriores para entradas cortas, pares idénticos, algunas descripciones largas, controles de compatibilidad y la interfaz pública bilingüe. El margen de un árbol no es una probabilidad.
- Dos clasificadores de 112 árboles y profundidad máxima 3 se entrenan en CPU. Se conserva el peso original de cada red ONNX. Los cortes proceden de cinco particiones de desarrollo agrupadas por par, con peso 3,5 para PAWS-X y coste adicional de 1,5 para un falso negativo. Se usan 960 pares anteriores de PAWS-X y 3400 de entrenamiento de STS-B. Los 420 de desarrollo de STS-B se miden por separado.

## Verificación

La evidencia permite recalcular las tablas sin red, sin instalar modelos y sin ejecutar inferencia. Desde el proyecto aplicar el parche y pasar la ruta real del JSON al comando.

```bash
python3 tests/nx_score28.py ../out/DEM-HCE-NX-Evidencia-V28.json
```

La unidad de evaluación es el par completo. La selección nueva se fija en `tests/nx_selection28.json` por semilla, huellas de las fuentes y exclusión de frases normalizadas usadas en desarrollo y evaluaciones previas. Se puntúan 120 pares de PAWS-X en español y 120 de STS-B traducido al español. En STS-B se considera positivo un valor de 4 o más. Las abstenciones y fallos computan como errores. El umbral estricto exige 229 aciertos. Los 600 pares de V27 son regresión. Una vez puntuada cualquier reserva, pasa a ser histórica.

La prueba de tareas `tests/nx_tasks28.py` crea proyectos temporales, comprueba cambios en disco, conflictos, planes, memoria entre procesos y reglas automáticas. Envía eventos de prueba a la API local. Sus 30 controles son funcionales y se informan aparte. El modo Agenda usa un proveedor simulado local. Los tamaños de pantalla son vistas de Chromium de escritorio.

## Reproducción del laboratorio

La evidencia conserva las órdenes y los inventarios de archivos, versiones y SHA-256 del laboratorio. Usar las mismas fuentes y respetar sus licencias. La construcción exige Rust con dependencias disponibles, ONNX Runtime para cada arquitectura, cabeceras y Android NDK. El entrenamiento usa NumPy, PyArrow, scikit-learn, tokenizers 0.22.2 y ONNX Runtime CPU. Ejecutarlo en otra copia con las rutas relativas documentadas en la evidencia, fuera de la carpeta de aplicación. La carpeta `v28` es para los resultados.

```bash
rustc --edition 2021 -O dem28/tests/nx_row28.rs -o v28/row
for k in e5 beto multi albert
do
    python3 dem28/tests/nx_features28.py "$k" > "v28/$k.f"
done
python3 dem28/tests/nx_fit28.py fast
python3 dem28/tests/nx_fit28.py full
cd dem28
cargo test --locked --offline
cargo test --locked --offline --features nx-bilingual
cargo test --locked --offline --manifest-path tools/nx-native/Cargo.toml
cargo build --locked --offline --features nx-bilingual
cargo build --locked --offline --release --features nx-bilingual --target aarch64-linux-android
cargo build --locked --offline --release --features nx-bilingual --target aarch64-linux-android --example termux_check28
```

Las variables de entorno para el destino cambian entre el anfitrión y ARM64. Las instrucciones en la evidencia distinguen ambos casos. La huella de cada compilación depende de la cadena de herramientas. El validador solo admite la pareja de binarios registrada.

## Teléfono con Termux

El archivo privado `DEM-Android-V28.run` contiene ambas versiones, el verificador, los modelos y la biblioteca ONNX. Comprobar su huella contra el Estado Maestro antes de usarlo. Requiere Termux con acceso a Descargas, Android ARM64, Bash, tar, gzip y las utilidades habituales. Reservar unos 1,2 GB durante la prueba. No precisa ADB ni root. La opción `--check` comprueba la carga sin iniciar DEM.

```bash
bash /sdcard/Download/DEM-Android-V28.run
```

El diagnóstico crea un directorio privado temporal y una configuración sin proveedores. Prueba primero V27 y luego V28. Descarta el directorio al terminar y muestra la ruta de un único JSON en Descargas o en HOME. Si se corta la ejecución puede quedar un diagnóstico parcial. La fase de carga de V28 busca 120 segundos, con tope de 200 ciclos y parada si se registra una temperatura de batería de 43 °C o más durante las comprobaciones. Si hay sensores visibles, lee el porcentaje y la temperatura de la batería por Termux:API o sysfs. Sin datos accesibles registra ausencia de medición. El muestreo de RSS mide el proceso, sin garantizar el pico absoluto. Dos minutos de observación no estiman la autonomía diaria.

Validar el JSON con `python3 tests/nx_report28.py ruta_del_informe.json`. El resultado es un autoinforme local sin atestación. El laboratorio usa QEMU con Bionic y una adaptación de liblog que se excluye del archivo del teléfono. No se extrapolan las latencias de emulación al dispositivo.
