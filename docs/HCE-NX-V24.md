# DEM HCE-NX V24 · Candidato experimental

V24 conserva el chat de Studio y añade la señal de similitud de multilingual-e5-small a la decisión en español. La traducción sigue siendo local y selectiva. El evaluador no activa herramientas. La mejora en la segunda colección vino acompañada de una regresión en la principal. Mantener V23 como referencia y conservar V24 para diagnóstico.

## Reproducir la evaluación

Partir de V23 con SHA-256 de SHA256SUMS.txt igual a `858c9c569f430d225892e8e9019267e53a5042707568f668d207e1f2acc87c2e`. Aplicar el parche V24 en una copia y verificar el manifiesto. El código utiliza la misma configuración que V23 para ONNX Runtime, los dos clasificadores en español y la traducción. Los nombres y las huellas de los doce recursos se encuentran en tools/nx-native/src/bilingual.json. Las dos adiciones de E5 son opcionales como conjunto. Si se detecta un conjunto parcial o una huella incorrecta, se interrumpe la comparación. El evaluador oficial de V24 exige el conjunto completo.

Con las dependencias de Rust en caché y ONNX Runtime de Linux disponible para el enlazador, ejecutar desde el árbol nuevo. Ajustar las rutas de las variables a los archivos locales. Usar el binario V23 y sus recursos originales para el control. Estos comandos no descargan modelos ni llaman a proveedores.

```bash
sha256sum -c --quiet SHA256SUMS.txt
cargo test --locked --offline --features nx-bilingual
cargo test --locked --offline
cargo build --locked --offline --features nx-bilingual
python3 tests/nx_studio_bench24.py "$DEM_BIN" "$MODELS" "$PAWS_ES_TEST" >paws.jsonl
python3 tests/nx_external_bench24.py "$DEM_BIN" "$MODELS" "$SUSHI" >external.jsonl
python3 tests/nx_score24.py "$EVIDENCE"
```

El último comando recalcula el resumen a partir de las respuestas incluidas en la evidencia, sin volver a ejecutar los modelos. La evidencia incluye el código que comprueba las huellas antes de unir las etiquetas. El script de PAWS-X requiere PyArrow. Los dos recorridos usan HTTP autenticado en la interfaz local. El calentamiento se guarda por separado. Un fallo de transporte invalida el recorrido completo y obliga a repetirlo con la misma selección.

## Protocolo y resultados

- PAWS-X español de Google, revisión `4cd8187c404bda33cb1f62b49b001115862acf37`. Los 250 pares disponibles después de excluir 1.740 índices previos y 10 repeticiones o coincidencias. Se descartaron los pares usados en validación, incluso al invertir el orden. V23 acertó 214 y V24 acertó 209.
- Sushi de GIL-UNAM, revisión `03c26e2c0988b39a7de605a70d86d4d9169e9954`. Tras deduplicar y descartar tres conflictos, se conservaron los 273 positivos inequívocos y 273 negativos elegidos por semilla. V23 acertó 263 y V24 acertó 399. La muestra contiene solo 28 primeras frases distintas y admite reformulaciones amplias.
- El total reúne 796 pares. Se necesitan 757 aciertos para superar el 95 %. V24 obtuvo 608, con 138 errores y 50 revisiones. Las revisiones cuentan como fallos. Este resultado mide equivalencia entre frases en español, no todo el producto. Las dos listas dejan de ser reservas independientes una vez puntuadas. No sumar los 5.083 negativos restantes ni las pruebas de software a la puntuación.
- El ajuste local utilizó únicamente desarrollo de PAWS-X y similitud de STS-B en español. No se reentrenaron los transformadores. Las coincidencias se excluyeron por par normalizado en ambos sentidos. No se conoce de forma exhaustiva el preentrenamiento de los modelos de terceros.

## Prueba sin ADB en Termux

Usar el paquete privado V24 en un teléfono ARM64 con Termux sin root. Reservar 1,2 GB libres antes de descargar. Si Android deniega acceso a Descargas, concederlo una vez con `termux-setup-storage`. El nombre predeterminado en Descargas debe coincidir con el comando. El SHA-256 de esta edición es `19f02a2c8da070d7067d61964bc9058ddc6611da6fd1d79cf211458232fcd750`.

```bash
bash /sdcard/Download/DEM-V24.run
```

El programa comprueba la arquitectura, el usuario, la integridad del contenido y los modelos. Crea un proyecto temporal fuera de la instalación existente y ejecuta 21 controles de Studio, incluidas tres rondas de traducción y reutilización de caché. El informe queda en HOME con un nombre aleatorio y también se muestra en pantalla. El script elimina su directorio temporal al salir. No envía datos. La batería y la temperatura pueden quedar sin datos si Termux:API no está disponible. Un ensayo corto no certifica estabilidad térmica prolongada.

Desde el árbol de desarrollo, validar la secuencia y la huella del informe con `python3 tests/nx_report24.py "$REPORT"`. El informe es una declaración local, sin atestación de hardware. El verificador rechaza la salida de laboratorio. Para volver a armar el paquete se necesitan el NDK, el destino aarch64-linux-android, el runtime ARM64 y los doce recursos.

```bash
cargo build --locked --offline --release --features nx-bilingual --target aarch64-linux-android
cargo build --locked --offline --release --features nx-bilingual --target aarch64-linux-android --example termux_check
python3 scripts/pack_probe24.py "$ARM_DEM" "$ARM_CHECK" "$RESOURCES" "$NEW_OUTPUT"
```

Para recuperar los recursos del paquete original en Linux, verificar primero la huella completa anterior. La posición 2134 es exclusiva de esta edición. NO utilizar el runtime ARM64 como biblioteca de Linux x86-64.

```bash
bash DEM-V24.run --check
dst=$(mktemp -d)
tail -c +2134 DEM-V24.run | gzip -dc | tar -xf - -C "$dst"
(cd "$dst" && sha256sum -c SHA256SUMS)
```
