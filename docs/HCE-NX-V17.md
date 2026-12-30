# HCE-NX V17 · Consultas breves locales

El parámetro opcional `--hce-nx-quick` permite pedir una respuesta breve desde la terminal. No abre el proyecto, no lee su historial ni acepta acciones. Primero intenta el intérprete aritmético PAL. Para los demás casos se necesita el servidor local de confianza con alias qwen3-4b en 127.0.0.1 puerto 8081. No envíes información privada a un proceso desconocido. En la línea de comandos los argumentos pueden quedar en el historial. Se desactivan proxy, redirecciones y razonamiento extenso. El límite es de 60 segundos.

```sh
dem --hce-nx-quick '¿Cuánto es 14 por 15?'
dem --hce-nx-quick '¿Cuál es el símbolo químico del calcio?'
dem --nx-choices 2 --hce-nx-quick 'Escoge el número par. A. 4 B. 7'
```

La respuesta se empaqueta localmente con acciones vacías. La modalidad de opciones admite 2 o 4 alternativas y fuerza una letra. No indica confianza. El planificador normal y las aprobaciones se conservan. El clasificador de nx_intent_v17.py queda limitado a diagnóstico.

## Reproducción

Construir con Cargo y el archivo de bloqueo. En un entorno de prueba sin conectividad externa, iniciar llama-server con el GGUF verificado V16, dos hilos de generación, cuatro de procesamiento por lotes, contexto 2048, CPU, una ranura, Jinja y sin UI. El directorio de pruebas debe contener los cuatro parquet de prueba con sus nombres de grupo y hashes de tests/nx_independent_v17.py. Las revisiones y direcciones figuran en la evidencia.

```sh
python3 tests/nx_independent_v17.py /ruta/a/datos freeze
python3 tests/nx_independent_v17.py /ruta/a/datos run
python3 tests/nx_replay_v17.py /ruta/a/DEM-HCE-NX-Evidencia-V16.json
```

El primer comando fija los índices con una semilla por grupo. El segundo alterna el orden de los dos sistemas sobre las preguntas de V16 y mide todas las respuestas externas mediante el mismo ejecutable nuevo. Los tiempos incluyen el proceso CLI en V17. Cada error o timeout se puntúa como fallo. El tercer comando reutiliza probabilidades V16. Los resultados por grupo no miden la calidad global de un agente.
