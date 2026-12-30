# HCE-NX · evolución neuro-simbólica experimental

Sobre el candidato exacto V10. No elimina rutas HCE, memoria, MCP, Studio ni recuperación. No habilita proveedores ni sustituye el supervisor. El interruptor `DEM_HCE_NX=1` (además de `DEM_HCE=1`) es opt-in. Nunca se activa automáticamente.

## Razonamiento determinista en Rust

En primer turno directo, sin cambio solicitado, reanudación, revisión obligatoria ni resultado previo, se acepta únicamente la gramática numérica acotada completa (aritmética entera, algunas expresiones Python y resto Rust i32). No se ejecuta Python, código generado, shell, red ni herramientas. Overflow, entradas extensas, expresiones ambiguas y requisitos no representados se abstienen. Se preserva la lógica previa de presencia, defensa y persistencia. Es una adaptación restringida del principio PAL, no un motor de programas arbitrarios ni un verificador general de hechos.

Diagnóstico sin proyecto: `dem --hce-nx-eval '¿Cuánto es 17 por 3?'`. El resultado es JSON con respuesta y acciones vacías o respuesta nula. Para probar el motor completo se usa el CLI normal con los dos interruptores. Deshabilitar NX conserva V10.

## E5 / SetFit

- E5 multilingüe cuantizado: Xenova/multilingual-e5-small, revisión 761b726dd34fb83930e26aab4e9ac3899aa1fa78. El código valida SHA-256 de ONNX y tokenizer antes de cargar. Solo CPU; pooling enmascarado y normalización L2.
- SetFit real: intfloat/multilingual-e5-small, revisión 614241f622f53c4eeff9890bdc4f31cfecc418b3. Entrenamiento contrastivo de último bloque (96 ejemplos, 24 pasos), head logístico, calibración Platt separada. No exportado aún a ONNX ni promovido.
- `nx_e5.py`: entrenamiento de cabeza congelada con corpus propio bilingüe, calibración independiente (límite inferior unilateral exacto de 95% cuando no hay errores de aceptación), evaluación sin solapamientos exactos con V3.
- `nx_eval_challenge.py`: ejemplos adversariales nuevos, excluidos de entrenamiento y calibración. La distribución no es un corpus real de solicitudes DEM.
- `nx_shadow.py`: protocolo local compatible con /v1/systemone. Siempre marca truncado/diagnóstico para que HCE no use sus decisiones. Sin rutas de producción. `models/nx-e5-head.json` contiene el candidato mixto no calificado.
- Bloqueo crítico: errores de rutina aceptados con alta confianza fuera de distribución. La precisión V3 aislada no justifica promoción. Ajustes futuros requieren otro holdout inédito y más muestras representativas por idioma, tareas ambiguas y cambios.

Reproducción: Python 3.12 en Linux, onnxruntime 1.23.2, numpy, scikit-learn, tokenizers; SetFit 1.1.3, Transformers 4.57.6, sentence-transformers 4.1.0, torch CPU 2.7.1 y safetensors. Usar assets locales fijados; sin inferencia externa. `nx_symbolic_bench.py` prueba binario compilado con oráculo independiente. `nx_hybrid_bench.py` compara Qwen local sin y con PAL y vuelve a ejecutar el fallback real; no evalúa todo el flujo de herramientas.

## Android ARM64

`nx_llama_android.sh` configura NDK r27d API 24, CMake/Ninja, GGML_CPU_KLEIDIAI=ON, fuentes locales fijadas, sin CURL ni OpenMP y sin root. La plataforma de teléfono requiere validación térmica, RAM, batería y rendimiento. El prototipo ONNX es Python/CPU Linux; la ruta móvil requiere binding C/C++/Rust o Android AAR y tokenizer local. No se presume que el wheel Linux funcione en Termux.

El artefacto oficial Maven `com.microsoft.onnxruntime:onnxruntime-android:1.23.2` incluye headers C y `jni/arm64-v8a/libonnxruntime.so`, SHA-256 e40f09d07dc53726b8bfbf48a7907673b8f86718a057655a62790a39874a7302. El AAR SHA-256 82048d1f462218adae4ba76477089ab0ba76093d84f733540066db1a8ba6b827. `nx_ort_probe.c` permite validar el ABI y el pooling E5 con IDs ya tokenizados, sin Java, Python o root en la propia ejecución nativa. El modelo debe ser verificado por el llamador; el probe no es un servidor ni una ruta de producción. Compilar con NDK clang API 24, headers del AAR, su libonnxruntime.so AArch64, `-Wl,-z,max-page-size=16384 -lm`. El tokenizer local y la gestión persistente de una sesión ORT quedan por integrar en DEM Android. La prueba hce_nx_ort compara vectores de la biblioteca C ejecutada en Linux frente al runtime Python.

## Veto contextual conservador

El análisis de errores encontró confusión entre preguntas factuales y consultas que dependen del historial. `nx_context_gate.py` identifica continuación explícita, referencias relativas al historial y referencias deícticas a objetos de un proyecto. Es un veto de aceptación rutinaria, no una clasificación profunda ni autorización de herramientas. `nx_context_audit.py` evalúa una colección nueva de 96 textos por categorías; `nx_prospective.py` fija una segunda colección de 128 textos nuevos, sustancialmente variados, comprobada sin solapamientos exactos con entrenamiento, calibración, V3 y retos anteriores. No entrenar con ellos. En la segunda colección aceptó 64/64 rutinas y se abstuvo en 64/64 deep; límite inferior exacto unilateral 95.43% para 64 aceptaciones sin error. El conjunto fue redactado internamente y no representa una muestra aleatoria de solicitudes reales de DEM; no se promueve. `nx_shadow.py` añade la marca diagnóstica `context_veto` y sigue absteniéndose siempre ante el router.

## Candidato nativo NX (V14)

`tools/nx-native` es un ejecutable Rust independiente y diagnóstico. Usa tokenizer Hugging Face Rust 0.22.2, ORT C API 1.23.2, una sola sesión persistente, máximo 128 tokens, prefijo E5, pooling enmascarado, normalización L2 y el mismo head y veto contextual que la referencia. Los pesos ONNX y el tokenizer se verifican por SHA-256 antes de arrancar; el head se valida por identidad de esos activos, dimensiones, coeficientes finitos y marca no calificada. No abre proveedores ni descarga modelos.

`scripts/nx_ort_android.sh` verifica el AAR y sus bibliotecas fijadas y compila con NDK r27d / Android API 24, ARM64, segmentos ELF de 16 KiB y Cargo bloqueado offline. Ejecutar con rutas de assets verificadas (ONNX y tokenizer en el mismo directorio), head y número de threads:
```
dem-nx-native /ruta/e5 /ruta/nx-e5-head.json 2 jsonl
# stdin: {"state":"¿Qué es un byte?"}
```
Para diagnóstico HTTP, cambiar `jsonl` por `http` y proporcionar puerto como último argumento. Solo escucha 127.0.0.1; sin autenticación, no exponerlo a red externa. Toda respuesta permanece marcada `truncated:true, diagnostic_only:true`; no sustituye la ruta de producción. El modo JSONL permite inspeccionar vectores mediante `embeddings:true`. ARM64 requiere el libonnxruntime.so oficial junto al binario o una ruta de carga confiable. La referencia Python se fija en `scripts/nx-reference-requirements.txt` para evitar cambios de API de tokenizers.

`scripts/nx_llama_android.sh` compila llama-server con KleidiAI, bibliotecas internas estáticas y sin UI integrada. No confundir ELF válido o símbolos enlazados con inferencia física. `tests/hce_nx_native.py` compara tokenización, embeddings, probabilidades y veto en Linux con assets reales. `tests/hce_nx_autonomy_real.py` requiere servidor Qwen real en loopback de un namespace aislado y comprueba memoria y efectos de archivos con oráculos independientes. `tests/hce_nx_android_device.py` es un harness físico de QA, no una instalación ni una promoción; requiere Termux ARM64 sin root, artefactos y modelo fijado. Registra hashes, salida, memoria, tamaño de página, batería cuando disponible y una generación Qwen local. Las mediciones del dispositivo siguen siendo obligatorias antes de calificar Android; no equivalen a cobertura integral.

### Protocolo compacto de archivos con Qwen administrado

Con `DEM_HCE=1`, `DEM_HCE_NX=1`, `DEM_HCE_MANAGED_LOCAL=1` y política local-only, solicitudes acotadas de archivo textual explícito pueden usar un contrato reducido. Conserva el contexto de memoria y resultados observados, los criterios, grafo, inventario, revisión, autorización y validadores; sustituye las guías extensas por un contrato de archivos y omite el contexto visual de Studio. Se limita a list/read/search/check/write/patch; no permite nuevas autorizaciones, terminal, borrado, red, estudio, Studio ni core. Otras solicitudes siguen con el contrato completo. Las propuestas de edición siguen exigiendo los controles normales; el harness de QA solo aprueba efectos exactos previamente autorizados sobre archivos sintéticos. `tests/hce_nx_compact.py` verifica reducción de caracteres y rechazo de terminal no solicitada con proveedor sintético; no equivale a precisión del modelo real.

El protocolo compacto usa prelectura determinista de un único archivo textual relativo explícitamente solicitado cuando la petición se refiere a su estado actual. Se realiza con la herramienta normal de DEM, se registra en el run y se entrega como observación no confiable al modelo. No ejecuta ni interpreta instrucciones del archivo. Si se va a crear un archivo nuevo, se inspecciona el directorio padre; una consulta a archivo inexistente falla en lugar de inventar contenido. Las preguntas históricas no activan prelectura; usan memoria y verificación normales. Se limitan los tipos de acciones de la respuesta, no se altera el gate de aprobación. La prelectura no asegura que el modelo interprete correctamente la evidencia: se sigue evaluando el resultado con el oráculo de aceptación.

En tareas acotadas de un archivo textual, una orden imperativa de creación/edición se mantiene como cambio solicitado aun cuando el usuario prohíba modificar **otros** archivos. Una prohibición global (por ejemplo, «no modifiques nada») conserva la lectura únicamente; no se amplía autorización. Los patches/escrituras del modelo deben coincidir con el único destino indicado y se rechazan si proponen otra ruta. El contrato exige una acción concreta cuando el usuario pidió cambiar algo, no una afirmación verbal. La aceptación comprueba bytes reales, no confía en status done por sí solo.

El runtime administrado usa un esquema JSON de acciones discriminadas por herramienta exclusivamente con el contrato compacto (`oneOf` y `const`, seis tipos admitidos, campos propios y `additionalProperties:false`). Así se evita ofrecer `start` o `target` en un `patch_file`; los campos obligatorios son los del mismo enum Rust. El resto de DEM conserva su esquema completo. No se omite el análisis estricto Rust ni el control de destino; las pruebas independientes distinguen conformidad del esquema y efectos reales.
