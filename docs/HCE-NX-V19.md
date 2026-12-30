# DEM HCE-NX · Traducción y verificación de equivalencia

Ruta local opcional para Linux CPU sobre el gestor HCE de V18. No sustituye el motor general, no abre proyectos ni invoca herramientas. No se incluye en el binario Android. Se mantienen separadas las dependencias anteriores y las de esta prueba. El entorno medido fue Python 3.12 con las versiones de scripts/nx-bilingual-requirements.txt. Verificar condiciones de licencia y procedencia antes de redistribuir modelos de terceros.

## Activos locales

El comando no descarga archivos. En un directorio ASSETS preparar copias locales de estas revisiones. El manifiesto scripts/nx_bilingual.json fija hashes SHA-256 y rutas. La inicialización comprueba los archivos requeridos antes de cargar pesos con weights_only y sin código remoto.

- mt/ usa Xenova/opus-mt-es-en en eadfd7c658a9d8929ac3b8e996b68a68e2c7d480. Colocar source.spm, vocab.json y los dos grafos de onnx/ directamente dentro de mt/.
- mb/ usa Poulami/bert-base-multilingual-cased-finetuned-paraphrase-PAWSX-v1 en 514708b721d42f326481354234349f800ec2a005. Colocar tokenizer.json, config.json y pytorch_model.bin.
- Para evaluación, guardar es/test-00000-of-00001.parquet y es/validation-00000-of-00001.parquet de google-research-datasets/paws-x en 4cd8187c404bda33cb1f62b49b001115862acf37 como es.parquet y dev.parquet dentro de ASSETS. Las etiquetas se quedan en el evaluador.

## Interfaz local

Ejecutar desde la raíz de DEM en un proceso persistente. Ejemplos de JSONL por stdin.

```sh
python3 scripts/hce-local.py bilingual --assets "$ASSETS" --mode translate <<'JSON'
{"text":"Pedro llamó a Juan antes de ir al aeropuerto.","keep":["Pedro","Juan"]}
JSON
python3 scripts/hce-local.py bilingual --assets "$ASSETS" --mode hybrid <<'JSON'
{"a":"El teatro está en Madrid.","b":"El teatro está en Lima.","language":"es"}
JSON
```

translate devuelve una vista en inglés. Con direct, translated o hybrid se comparan dos oraciones. La respuesta Sí/No conserva el idioma de entrada. El modo automático usa py3langid. Establecer language en es o en si el idioma ya se conoce, especialmente en frases cortas o mezcladas. El inglés se procesa directamente. Para nombres, expresiones regionales y otras cadenas que deban permanecer exactas, incluirlas en keep. Se enmascaran segmentos técnicos reconocidos y se comprueba el inventario de marcadores al restaurarlos. La protección no cubre automáticamente toda entidad ni garantiza el sentido de la frase. El texto original es la fuente para cualquier operación. Nunca ejecutar la traducción como comando.

La traducción usa Marian cuantizado, decodificación voraz y caché de atención. El verificador puntúa cada par conjuntamente con mBERT. El modo híbrido promedia los márgenes de los logits con peso 0,5 por idioma. El signo determina la clase. Si el traductor rechaza un marcador, translated se abstiene y hybrid usa la lectura original y registra fallback. Los márgenes no son probabilidades calibradas. La salida es de diagnóstico y actions queda vacío.

## Reproducción

En Linux con libseccomp, desde la raíz de DEM, el envoltorio bloquea nuevas conexiones de red para las pruebas.

```sh
python3 tests/nx_offline19.py tests/hce_local.py
python3 tests/nx_offline19.py tests/nx_cli19.py "$ASSETS"
python3 tests/nx_offline19.py tests/nx_bench19.py "$ASSETS" > medida.jsonl
```

La primera línea registra carga y configuración. Después se calienta una vez y se usan tres trabajadores sobre 200 pares con idioma español conocido, sin reutilizar traducciones entre pares. Los cronómetros internos miden por separado las dos ramas dentro de la misma ejecución híbrida. Se alterna el orden. La latencia híbrida es el tiempo completo de ambas ramas y su combinación. No equivale a tres lanzamientos en frío ni al tiempo de una conversación. El inicio, la cola, la serialización y la detección automática de idioma quedan fuera de las medianas. El porcentaje principal cuenta cada error o abstención como fallo. No volver a utilizar estos ejemplos como evaluación inédita.

## Comprobación adicional de hechos

La opción --review-facts pide revisión si cambia el conjunto con repeticiones de cantidades, nombres detectados por mayúsculas o cadenas de keep. En ese caso answer queda en null. No interpretar unverified_answer como una decisión. Es una comprobación conservadora que puede marcar alias o diferencias de formato y pasar por alto inversiones de roles, negaciones o nombres al inicio. Se añadió al observar un fallo en una prueba de consola de Madrid y Lima. Está desactivada en la comparación de 200 casos y no se le atribuye ninguna mejora de exactitud en esa muestra.

Ejecutar tests/nx_fact_guard19.py y tests/nx_smoke19.py con el mismo envoltorio offline. Solo el segundo requiere ASSETS. Los archivos de resultados se guardan por separado para mantener el parche sin datos de prueba externos ni pesos.
