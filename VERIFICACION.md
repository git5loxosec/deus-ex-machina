# Verificación de DEM v2.0.0

Pruebas de desarrollo en Linux x86-64 con espacios de trabajo temporales. Los ensayos con proveedores emplean servidores locales que devuelven planes controlados. La compilación de Android se inspeccionó como ELF. Queda pendiente el ensayo en un teléfono físico con Termux y con un modelo real.

## Pruebas disponibles

| Prueba | Comprobaciones |
|---|---|
| `cargo test --locked` | 51 pruebas del núcleo, incluidos el historial, la memoria, las ediciones, los módulos, la selección de destino y la recuperación. |
| `tests/version.py` | Comprueba el lema completo en la bienvenida, el desbordamiento horizontal y la versión en terminal, título y ajustes. |
| `tests/portrait.py` | Reproduce el diálogo original, cierra y abre DEM, verifica dos afirmaciones seguidas y una variante dorada. Comprueba la imagen, el PNG, la ausencia de llamadas al modelo y los archivos intactos. Luego fuerza una ambigüedad con un proveedor simulado y comprueba la aplicación en el chat. |
| `tests/checkpoint.py` | A 320 × 640, comprueba dos páginas de doce turnos, pulsaciones simultáneas, una nota desde terminal, una tercera página de decisiones, reinicio y respuesta a una pregunta antigua. |
| `tests/continuity.py` | Reproduce la pregunta sobre la UI, reinicia el servidor, contesta «Cian y violeta» y mide cuatro estilos. Comprueba el intercambio de colores, deshacer, rehacer, decisiones, hilos, búsqueda, conflictos de estilo, cancelación y la respuesta a un proveedor simulado tras un nuevo reinicio. |
| `src/tests.rs`, memoria | Reconstruye el índice corto, recupera una referencia tras 200 turnos, recorre 202 entradas por páginas y comprueba el aislamiento. Verifica la recuperación de preguntas antiguas, el rechazo de una copia corrupta o de otro proyecto y la conservación del destino si ya hay memoria. |
| `tests/dialogue.py` | Repite la conversación con cuatro peticiones de fondo y dos de retirada del filtro. Comprueba el estado en 384 × 686, la ausencia de llamadas a un proveedor simulado, el contenido intacto de HTML y CSS, las respuestas consecutivas, el reinicio, deshacer y rehacer. Una regla CSS de prueba obliga a detectar un efecto persistente y a informarlo como resultado parcial. |
| `tests/dialogue.py` con instrucciones de proyecto | El proveedor simulado intenta editar ante una pregunta de explicación. Después propone dos lecturas idénticas en una tarea de página. Se exige que el motor ejecute una sola lectura y conserve el parche pendiente de aprobación. |
| `tests/defense.py` | Interrupción de un trabajo supervisado, invalidación de aprobaciones de dos proyectos, enlace retirado tras recuperar, conservación de notas y ficheros, detección de cambios del paquete activo, revisión desde la terminal y pausa de los modelos. Cuenta las peticiones del servidor simulado para confirmar que la cuarta nunca se envía. |
| `tests/objective.py` | Contador de nueve a once con recarga y aviso solo al llegar a diez. Plan incompleto rechazado, segunda propuesta con prueba propia que da por bueno el resultado pero falla la interacción exigida, y contención desde la pantalla móvil. |
| `tests/aceptacion.py` | 20 peticiones locales de apariencia y seguimiento. Compara el estado que devuelve DEM. |
| `tests/components.py` | Crea un contador antes de Enviar, lo mueve junto al logo, comprueba su estado, crea y retira un menú, edita la fuente en vivo y rechaza una prueba fallida. Incluye la invocación de Bash y la conexión de un botón con un comando creado en DEM Core. |
| `tests/components.py` con proveedor simulado | El servidor genera un identificador y un color aleatorios. Devuelve un módulo que monta un menú antes de `#pinForm`. La prueba abre el menú, aplica el color a Enviar y comprueba la reversión. Verifica lectura, tránsito del código, pruebas y ejecución. La comprensión lingüística de un modelo comercial o local queda fuera de este ensayo. |
| `tests/commands.py` | Comprueba escritura, persistencia, invocación, cambio y retirada de un comando. Una aprobación pendiente mantiene el texto revisado aunque ya exista otra versión. |
| `tests/studio.py` | Flujo del editor, terminal, notas, controles, historial y vista previa en seis tamaños por motor. |
| `tests/live.py`, `tests/lab_ui.py` | Dos pestañas, selección, actualizaciones en caliente, conservación de borradores, recarga, reversión, pruebas en copia y corrección simulada. |
| `tests/universe.py`, `tests/missions.py` | Fondos dibujados, foto local, efectos, comprobación de estilos, código, rutinas y recuperación. |
| `tests/interpret.py`, `tests/contracts.py`, `tests/workflow.py` | Selección del proyecto, planes incompletos, corrección, reanudación, contexto, cinco adaptadores y síntesis con proveedores simulados. |
| `tests/improve.py`, `tests/lab_core.py`, `tests/release.py` | Fallo deliberado de Rust, corrección en copia y compilación. La prueba de instalación modifica el texto de estado, conserva el ejecutable anterior y arranca la versión nueva en un directorio temporal. |

Las pruebas de navegador se ejecutaron con Playwright sobre Chromium, Firefox y WebKit. Los tamaños generales son 320 × 580, 390 × 844, 844 × 390, 768 × 1024, 1024 × 768 y 1440 × 900. El laboratorio integrado prueba cada propuesta en 320 × 580, 360 × 800, 768 × 1024 y 1366 × 768. Los tamaños emulados no garantizan compatibilidad con todos los dispositivos físicos.

## Comprobaciones de esta entrega

El ejecutable Linux imprime `DEM v2.0.0`. Con Chromium, Firefox y WebKit se comprobó la versión a 320, 384, 390, 844, 768 y 1440 píxeles de ancho. Se ejecutaron las 51 pruebas del núcleo y los 20 casos locales de interpretación. Se ensayó la actualización de once bases de desarrollo con bases originales y personalizadas. Se verificó la conservación de notas y la recuperación de las personalizaciones desde el historial. La migración desde la publicación v1 de GitHub queda sin verificar.

El binario Android usa el destino `aarch64-linux-android`, NDK r27c y API 24, con segmentos de carga alineados a 16 KiB. Se verificó la estructura del ejecutable y la integridad del paquete. Falta probarlo en un teléfono físico.

## Repetir en Linux

Para estos ensayos usa el ZIP de código. Ejecuta desde el directorio extraído. Usa Python 3 con Playwright y sus navegadores disponibles. Puedes indicar otra instalación de Chromium mediante `DEM_CHROMIUM`. Los comandos de Rust requieren el compilador y las dependencias de Cargo.

```bash
sha256sum -c --quiet SHA256SUMS.txt
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked --release
export DEM_TEST_BIN="$PWD/target/release/deus-ex-machina"
python3 scripts/bench-state.py "$DEM_TEST_BIN"
python3 scripts/bench-history.py "$DEM_TEST_BIN"
python3 tests/aceptacion.py --dem "$DEM_TEST_BIN" --detalle
python3 tests/defense.py
python3 tests/commands.py
python3 tests/workflow.py
python3 tests/contracts.py
for motor in chromium firefox webkit
do
    for prueba in version portrait checkpoint continuity dialogue objective components studio live lab_ui universe missions interpret
    do
        python3 "tests/$prueba.py" "$motor" || exit 1
    done
done
```

Las siguientes pruebas compilan código en directorios temporales. Pueden consumir varios GiB y tardar varios minutos. Para los ensayos de esta entrega se reutilizó la caché de dependencias de Cargo. La aplicación de prueba y la versión optimizada se compilaron a partir de las fuentes modificadas.

```bash
python3 tests/improve.py
python3 tests/lab_core.py
python3 tests/release.py
```

## Comprobación en Termux

Tras instalar, ejecuta `dem --version`. Debe mostrar `DEM v2.0.0`. Abre `dem --open` y sigue «Probar desde el móvil» en docs/GUIA.md. Prueba después la creación del comando `directorio` y su botón. Para ejecutar el control de interpretación local en Termux con Python instalado usa `python tests/aceptacion.py --dem "$(command -v dem)" --detalle` desde la carpeta extraída.


## Kit de aceptación para el teléfono

El ZIP aparte `DEM-v2.0.0-Pruebas.zip` incluye 51 comprobaciones del ejecutable desde Python, entre ellas los 20 casos visuales de interpretación. Son independientes de las pruebas Rust. En Termux, con DEM instalado y Python disponible, puedes usar `python /sdcard/Download/DEM-v2.0.0-Pruebas.zip --salida /sdcard/Download`. El informe JSON se puede abrir desde el cuaderno HTML del mismo paquete.

El cuaderno propone 87 casos manuales, con una selección inicial de 20. Sirven para comprobar la experiencia en tu dispositivo y las respuestas de proveedores reales. Las mediciones de navegador de esta entrega usan tamaños emulados y proveedores controlados para las pruebas que necesitan un modelo.

## Registro de la revisión v2.0.0

| Área | Resultado observado |
| --- | --- |
| Núcleo | 51 de 51 pruebas Rust. Formato y Clippy completados. |
| Ejecutable Linux | 51 de 51 casos del kit. Los 20 de interpretación forman parte de esos 51. |
| Navegador | 13 suites por motor en Chromium, Firefox y WebKit. La prueba de edición en vivo con dos pestañas en Firefox agotó el tiempo en dos ejecuciones y pasó al repetirse por separado. Las 13 suites de Firefox también pasaron juntas en la repetición posterior. No se determinó la causa de la intermitencia. |
| Conversación del retrato | El diálogo, los dos mensajes de aceptación, el reinicio, la variante dorada y el PNG pasaron en los tres motores. Se comprobó también una aclaración de destino con un modelo simulado. |
| Cuaderno de pruebas | Se probó la selección de 20 y 87 casos, las notas, la búsqueda, la lectura del informe JSON y la descarga de texto en los tres motores. El contenido de los 87 ensayos queda para la validación manual. |
| Actualización | 22 combinaciones locales con bases originales y personalizadas. Los ensayos cubren las versiones de desarrollo 3.0 a 3.3, 4.0 a 4.4, 4.4.1 y una compilación preliminar de v2. |
| Instalación | Se comprobó la instalación en un entorno Linux temporal, el respaldo del ejecutable, la memoria y 84 archivos integrados. La revisión del binario Android fue estática. |

Los resultados pertenecen a esta revisión local. Falta la ejecución en un dispositivo Android real, el diálogo con Gemini real, la actualización desde la v1 publicada y la ejecución del flujo dentro de GitHub Actions.
