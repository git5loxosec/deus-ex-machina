# DEM HCE · V29 experimental

El parche consolidado parte de `772723adfc0250cf5aa0e7428cc2dab62a785b9d` de la rama `prueba/hce-experimental`. Incluye los cambios locales anteriores hasta V28. En una copia limpia de esa base, con el parche y la evidencia en la carpeta superior, se puede reconstruir el árbol y verificar los resultados sin descargar modelos.

```bash
git apply --check ../DEM-HCE-Consolidado-V29.patch
git apply --whitespace=nowarn ../DEM-HCE-Consolidado-V29.patch
sha256sum --quiet -c SHA256SUMS.txt
python3 tests/nx_score29.py ../DEM-HCE-NX-Evidencia-V29.json
python3 tests/nx_report29_test.py
```

El manifiesto sigue la cobertura de V28. El propio manifiesto y los flujos de GitHub `cognicion.yml`, `compatibilidad.yml` y `regresion.yml` se compararon aparte en el ensayo de reconstrucción. El parche contiene código y pruebas. El diagnóstico privado incluye modelos, biblioteca de inferencia y ejecutables compilados.

## Cambios y límites

- El planificador separa los pasos y los criterios de comprobación fuera de comillas. Conserva nombres con espacios y el contenido exacto de documentos como `«A | B => C»`. Antes de escribir, mantiene la propuesta, la aprobación, el control de conflictos y la verificación posterior. Un criterio explícito de coincidencia parcial que coincide con el texto de la receta puede guardar el campo opcional `match_fragment`. V29 lee las agendas anteriores. Antes de volver a un binario que rechace campos desconocidos, restaurar la copia previa de cualquier agenda que use ese campo.
- El comparador distingue algunas inversiones de sujeto, trayecto, referencia, alcance, estado, número y unidad. Admite equivalencias acotadas entre voz activa y pasiva, relaciones recíprocas, posiciones inversas y conversiones enteras. Estas reglas se limitan a estructuras reconocidas. Una comparación carece de permisos para ejecutar el texto que recibe.
- Se mantienen los dos conjuntos de árboles de V28. Cuando hace falta la segunda etapa, se evalúa ALBETO y se acotan las dos ramas de cada división que aún necesita el modelo multilingüe. Se omite esa inferencia si el límite inferior es al menos 0,50 o el superior es menor que −0,85. El intervalo cubre tanto la decisión como los umbrales de traducción y revisión. Se evalúan ambos órdenes en una misma sesión CPU con búferes independientes a partir de cuatro hilos lógicos disponibles. Si el proceso que ejecuta la inferencia recibe `DEM_NX_SERIAL=1` o la creación de hilo falla, el cálculo se hace en serie.
- La regresión logística exploratoria vive solo en las pruebas de Python. Los errores detectados en PAWS-X impiden sustituir el comparador por ella. En particular, el solapamiento de vocabulario puede ser casi total cuando se invierten los papeles.

## Repetición del ensayo

Se usaron Rust 1.101.0, Python 3.12, ONNX Runtime CPU 1.23.2 y los doce recursos fijados en `tools/nx-native/src/bilingual.json`. Los ensayos de inferencia requieren archivos locales. En Linux se usó el perfil de desarrollo con depuración desactivada. Configurar `NX_ORT_INCLUDE`, `NX_ORT_LIB` y la ruta de carga de la biblioteca para la arquitectura de destino. Para Android se usó el NDK r27d, API 24, alineación de 16 KiB, destino `aarch64-linux-android` y perfil de publicación.

```bash
cargo test --locked --offline
cargo test --locked --offline --features nx-bilingual
cargo test --locked --offline --manifest-path tools/nx-native/Cargo.toml
cargo build --locked --offline --features nx-bilingual
cargo build --locked --offline --release --features nx-bilingual --target aarch64-linux-android
cargo build --locked --offline --release --features nx-bilingual --target aarch64-linux-android --example termux_check28
```

Con las rutas absolutas de los ejecutables locales en `V28` y `V29`, la carpeta de modelos en `MODELOS`, los datos en `CORPUS` y la evidencia anterior en `LOG28`, los siguientes programas escriben JSON por líneas. Los ensayos que detectan incumplimientos de misión devuelven un código distinto de cero y conservan todos los resultados.

```bash
python3 tests/nx_tasks28.py "$V29" "$MODELOS"
python3 tests/nx_missions29.py "$V29" "$MODELOS"
python3 tests/nx_variants29.py "$V29" "$MODELOS"
python3 tests/nx_relations29.py "$V29" "$MODELOS"
python3 tests/nx_latency29.py "$LOG28" "$CORPUS" "$MODELOS" "$V28" "$V29"
python3 tests/nx_latency29.py "$LOG28" "$CORPUS" "$MODELOS" "$V28" "$V29" --reverse
python3 tests/nx_bench29.py freeze "$CORPUS"
for grupo in wikipedia newswire paws-28 stsb-28 paws-27 stsb-27
do
    python3 tests/nx_bench29.py run "$CORPUS" "$grupo" "$V29" "$MODELOS"
done
```

Las misiones incluyen proyectos temporales, API autenticada, CLI, SQLite, revisión de archivos y eventos de orientación enviados a la API. Las 36 variantes combinan tres enunciados, tres estilos de comillas y cuatro contenidos. Son pruebas de una misma familia de problemas. Los 25 contrastes de relaciones se usaron para desarrollar las reglas y se ensayaron en ambos sentidos. Ninguna de estas series mide la autonomía general.

## Datos y separación

El archivo `nx_selection29.json` fija las huellas del material previo y los dos grupos de 120 pares del [conjunto español de SemEval 2015](https://alt.qcri.org/semeval2015/task2/data/uploads/sts2015-es-test.zip), guardado como `es15.zip`. Se excluyen las formas normalizadas ya vistas, incluso cuando coinciden con un solo lado del par. Es una evaluación binaria propia con corte inclusivo de 3 sobre 4. La decisión de revisar y cualquier fallo cuentan como desaciertos. Se informa también la recuperación de positivos y el resultado de responder siempre en negativo. Los 240 y 600 casos de PAWS-X y STS-B son regresiones históricas. Se conserva el corte de 4 sobre 5 para STS-B.

Para el clasificador exploratorio se usaron [entradas españolas de 2014](https://alt.qcri.org/semeval2014/task10/data/uploads/sts-es-test.2014.tar.gz) y [etiquetas del organizador](https://alt.qcri.org/semeval2014/task10/data/uploads/sts-es-gs-2013.zip), guardadas como `es14.tar.gz` y `es14.zip`. El programa necesita PyArrow para los Parquet, NumPy 2.3.5, scikit-learn 1.8.0, tokenizers 0.22.2 y ONNX Runtime 1.23.2. En otra selección de 240 pares de 2015 se conservaron 80 de Wikipedia y 160 de noticias. Las 626 filas de ajuste excluyen repeticiones y solapamientos registrados con ambos grupos de prueba. Se desconoce el contenido del preentrenamiento de los modelos.

```bash
export OPENBLAS_NUM_THREADS=1 OMP_NUM_THREADS=1 TOKENIZERS_PARALLELISM=false
python3 tests/nx_shadow29.py split "$CORPUS"
python3 tests/nx_shadow29.py fit "$CORPUS" "$MODELOS" > prueba.jsonl
python3 tests/nx_shadow29.py reference "$CORPUS" "$V29" "$MODELOS"
python3 tests/nx_shadow29.py audit "$CORPUS" "$MODELOS" prueba.jsonl
```

La selección del corte usa predicciones fuera de muestra interna en cinco particiones. Se maximiza la recuperación con una tasa de falsos positivos de hasta el 7,5 % en calibración, desempatando por especificidad. El archivo de evidencia conserva las características, los coeficientes y las salidas. El recuento sin conexión comprueba el corte y las predicciones del modelo ajustado. No vuelve a entrenar ni ejecuta los modelos.

## Diagnóstico físico

El paquete privado compara 21 controles de V28, 29 de V29 y una fase repetida en V29 de hasta 200 ciclos con objetivo de dos minutos. La lectura de 43 °C o más en la batería en los controles de carga interrumpe esa fase. Termux:API o sysfs pueden aportar las lecturas. Los datos ausentes quedan marcados. La emulación solo sirve como comprobación funcional.

Con unos 1,2 GB libres antes de la descarga y acceso de Termux a Descargas, ejecutar en Android ARM64 sin root.

```bash
bash /sdcard/Download/DEM-Android-V29.run
```

El diagnóstico se aísla en una carpeta temporal, elimina esa carpeta al salir normalmente y emite un archivo local `DEM-Android-V29-XXXXXXXX.json`. No instala DEM ni envía el informe. Examinarlo con `python3 tests/nx_report29.py RUTA_DEL_INFORME`. Solo reconoce las dos huellas de ejecutables previstas y distingue falta de sensores, prueba parcial y resultado completo. Es un autoinforme del dispositivo, sin atestación.
