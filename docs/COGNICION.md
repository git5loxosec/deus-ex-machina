# DEM · edición experimental de cognición

Base de código `ce5494d1d7d0bba822f0f5e1be08bc2ae978e156`. Se conserva la versión de compatibilidad 2.0.0. Esta compilación experimental se distingue por el campo `reasoning_graph` en las tareas que usan el planificador.

## Cómo probarla en Termux

Extrae los archivos dentro de HOME, entra en la carpeta de fuentes y usa Rust y clang. Para conservar intacto el ejecutable instalado, compila y prueba esta copia en un espacio temporal.

```bash
cargo build --locked --release -j 1
export DEM_WORKSPACE="$(mktemp -d)"
target/release/deus-ex-machina --serve --open
```

En Studio pide «Crea un botón en tu interfaz dentro de Ajustes para alternar entre tema claro y oscuro». Revisa la propuesta, prueba y activa. En Ajustes comprueba la etiqueta, el contraste y ambos cambios consecutivos. Pide «Mueve el botón “Tema” antes de Enviar» y después «Mueve el botón “Tema” a Ajustes». Comprueba que solo haya una copia. El directorio temporal no contiene tus proyectos. Al terminar, cierra esa sesión de terminal.

La instalación habitual con `bash install.sh --build` sustituye el ejecutable instalado. El ZIP de fuentes no incluye pesos, claves ni ejecutables de Android.

## Nueve mejoras en evaluación antes de la beta

1. **Incertidumbre.** El planificador distingue inspecciones, pruebas de archivos y fuentes pendientes. Si falta una fuente y detecta una atribución de lectura sin respaldo, solicita una corrección y, si persiste, pide el documento. Las expresiones reconocidas cubren casos concretos.
2. **Cambio de estrategia.** El historial de fallos y las correcciones influyen en la siguiente acción. En modo adaptativo se intenta otro proveedor configurado al replantear. Hay un límite de ocho rondas.
3. **Aprendizaje.** El catálogo de estudio añade once guías al libro de Rust. Conserva pasajes, revisiones y preguntas pendientes por proyecto. Consulta [Estudio](ESTUDIO.md) para elegir cuándo usar la red o compartir fragmentos. Los pesos de los modelos permanecen intactos.
4. **Visión.** Studio busca controles tapados, desbordamientos y lienzos vacíos. Evalúa el fondo generado en una cuadrícula de 16 × 12 sin incluir fotos. El laboratorio prueba cuatro anchos. En una sesión con Studio, usa `:vision` para revisar mediciones recientes. Para una segunda opinión, guarda una captura PNG de hasta 2 MiB y 4096 píxeles por lado en el proyecto y usa `:vision imagen captura.png`. Esta orden explícita envía la imagen completa al servidor visual local configurado. Sus tres indicadores son orientativos y no autorizan acciones.
5. **Objetivo.** Se verifican condiciones observables de módulos y revisiones de archivos. En pedidos inequívocos con un texto entre comillas, como «que contenga literalmente», se comprueba su presencia en los archivos modificados. Para probar comportamiento hacen falta pruebas específicas.
6. **Memoria.** Un grafo en SQLite enlaza conceptos y herramientas por ejecución. Usa hasta 500 registros recientes del proyecto y selecciona hasta doce experiencias que coincidan en dos conceptos o más. Solo aporta recuentos de aciertos verificados y fallos. Excluye conversaciones privadas, terminal y argumentos. Al borrar la memoria del proyecto también se elimina el índice.
7. **Alternativas.** Con `-m ensemble` los proveedores consultados en paralelo reciben el contexto. Si ofrecen escrituras o parches sobre el mismo conjunto de archivos, DEM los simula por separado en memoria. Comprueba anclajes, formato JSON o TOML, sintaxis Rust acotada y literales. Prefiere un cambio menor entre los válidos. Una simulación no sustituye la compilación. Otros tipos de planes conservan la revisión por modelo.
8. **Inferencia híbrida.** En `fallback`, `DEM_ADAPTIVE=1` ajusta el orden con latencias suavizadas durante el proceso, fallos recientes y complejidad. `DEM_REMOTE_PENALTY_MS` expresa la preferencia por ahorrar llamadas externas como milisegundos equivalentes, con 300 por defecto. No mide dinero. `DEM_LOCAL_ONLY=1` restringe el enrutador a Ollama o llama.cpp en el equipo y desactiva las consultas oficiales de estudio. No configura un cortafuegos para otros procesos.
9. **Evolución controlada.** Al probar DEM Core en copia se ejecuta Cargo antes y después. La propuesta debe conservar cada prueba aprobada por nombre. Un cambio de huella al guardar revierte la transacción. Se muestran tiempos con compilación incluida. Para medir latencia en tareas equivalentes usa `:evolucion base` y `:evolucion comparar`. La aprobación de una propuesta y la instalación de un ejecutable son operaciones separadas. La copia aísla los archivos de trabajo, pero ejecutar Cargo requiere confiar en el código.

## Funciones de base

1. **Disponibilidad.** Hasta dos reintentos de inferencia ante 502, 503 y 504, con espera creciente y variación aleatoria. Un 429 sin tiempo explícito abre una pausa. Las esperas largas se delegan al período de pausa. Las acciones, aprobaciones y comandos se mantienen fuera de ese ciclo. Un fallo persistente conserva el mecanismo de reanudación.
2. **Interpretación.** Señales de interfaz, programación y memoria basadas en el vocabulario del proyecto, conceptos y similitud. Sirven de contexto al planificador. Los permisos se resuelven por separado.
3. **Memoria.** La búsqueda local existente sigue activa. Con un codificador opcional se reordenan los extractos previamente seleccionados, mediante similitud coseno y fusión recíproca de rangos. Una respuesta inválida o lenta conserva el orden original. Esta primera implementación no construye un índice neuronal de todo el archivo.
4. **Planificación.** Se persiste un grafo lineal de fases y la etapa observada. El siguiente turno puede consultar la ejecución previa. La orquestación de tareas sigue usando la agenda existente. El grafo orienta al modelo y las comprobaciones siguen dependiendo de la evidencia real.
5. **Studio.** Movimiento local entre anclajes reconocidos y control de solapamiento, dimensiones y nombre accesible en el laboratorio. El interruptor de tema se puede proponer sin proveedor o ante un 503 en peticiones simples con destino explícito. El generador evita sobrescribir el archivo de tema existente. Las pruebas visuales externas usan un proyecto temporal.
6. **Código.** Lecturas de Rust con índice de símbolos AST mediante syn. Si falla el análisis, se conserva la lectura textual. Los parches siguen usando coincidencias exactas. El análisis no cubre otros lenguajes.
7. **Aprendizaje.** Sobre los últimos 24 registros de cada proyecto se buscan al menos dos procedimientos verificados semejantes. Se reutilizan nombres de herramientas de observación. Se descartan órdenes, argumentos y resultados. Un fallo reciente relacionado interrumpe la búsqueda de patrones previos.
8. **Inferencia.** El proveedor local admite una API compatible con llama.cpp además de Ollama. El proceso del modelo se administra por separado. El flujo de CI incluye compilación para Android ARM64 con NDK.
9. **Medición.** Las pruebas separan contratos simulados, resultados de navegador y aceptación física. La latencia de un servidor simulado incluye el arranque del CLI y la base temporal. No estima velocidad de un modelo real.

## Opciones locales

El proveedor de chat se configura en la sección existente de `~/.config/dem/config.toml`. Usa un servidor de confianza vinculado a la interfaz de bucle local. El sufijo /v1 selecciona el protocolo de llama.cpp. Sin ese sufijo se conserva Ollama.

```toml
[providers.local]
enabled = true
model = "local"
endpoint = "http://127.0.0.1:8081/v1"
```

- `DEM_ADAPTIVE=1` da preferencia al proveedor local en consultas directas y a modelos cuyo nombre contiene «reason» en tareas complejas. Conserva la selección explícita de un modelo y el consenso. Otros proveedores habilitados pueden recibir contexto si falla el primero. Para trabajar sin nube deshabilita los proveedores remotos.
- `DEM_EMBED_PORT=8082` habilita un servidor local con EmbeddingGemma y POST /v1/embeddings. Recibe la consulta y hasta ocho extractos. Tiempo máximo de 1,8 segundos. No se siguen redirecciones. Omite la variable para mantener la búsqueda habitual.
- El análisis de capturas requiere `DEM_VISION_PORT` y permite elegir `DEM_VISION_MODEL`. El servidor local debe aceptar imágenes por `/v1/chat/completions` y devolver JSON.

## Reproducción en Linux

```bash
cargo fmt --all --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo build --locked
python3 tests/cognition.py
python3 tests/frontier.py
python3 tests/lab_core.py
python3 tests/aceptacion.py --dem target/debug/deus-ex-machina
python3 qa/__main__.py --dem target/debug/deus-ex-machina --salida "$(mktemp -d)"
python3 tests/components.py chromium
python3 tests/vision_local.py
```

Las dos últimas pruebas usan Playwright con Chromium. Se puede indicar su ejecutable con DEM_CHROMIUM. La verificación física del criterio 53 sigue requiriendo un teléfono.
