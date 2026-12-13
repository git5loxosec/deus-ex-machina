# Verificación de DEM v2.0.0

Pruebas de desarrollo en Linux x86-64 con espacios de trabajo temporales. Los ensayos con proveedores emplean servidores locales que devuelven planes controlados. La compilación de Android se inspeccionó como ELF. Queda pendiente el ensayo en un teléfono físico con Termux y con un modelo real.

## Pruebas disponibles

| Prueba | Comprobaciones |
|---|---|
| `tests/android.py` | Clientes simulados en Linux, lectura incompleta, errores, desconexión antes de aprobar, compilación real de una caja de Rust, proyecto y avisos tras reiniciar. En Studio también comprueba voz, archivos, fotos y vistas de 320, 384, 768, 1440 y 820 px. |
| `tests/agenda.py` | Plan táctil, dependencias, confirmación, aislamiento entre proyectos, bloqueo y verificación a 320, 384, 768 y 1440 px. |
| `cargo test --locked` | 65 pruebas del núcleo, incluidos el historial, la memoria, las ediciones, los módulos, la selección de destino y la recuperación. |
| `tests/version.py` | Comprueba el lema completo en la bienvenida, el desbordamiento horizontal y la versión en terminal, título y ajustes. |
| `tests/reasoning.py` | Simula un modelo que comprueba otro archivo, una edición externa y un cierre válido. Prueba también la conversación, una capa de efectos oculta y el cambio de proyecto con un borrador en una pantalla táctil emulada. |
| `tests/portrait.py` | Comprueba el seguimiento de un autorretrato entre sesiones y la creación de una variante de color. Verifica la imagen, la descarga PNG, la ausencia de llamadas al modelo y que el proyecto no cambie. También comprueba la aclaración de un destino ambiguo con un proveedor simulado. |
| `tests/checkpoint.py` | A 320 × 640, comprueba dos páginas de doce turnos, pulsaciones simultáneas, una nota desde terminal, una tercera página de decisiones, reinicio y respuesta a una pregunta antigua. |
| `tests/continuity.py` | Comprueba que una respuesta de paleta retoma la pregunta pendiente tras reiniciar y verifica cuatro estilos. Cubre deshacer, rehacer, decisiones, hilos, búsqueda, conflictos de estilo, cancelación y seguimiento con un proveedor simulado. |
| `src/tests.rs`, memoria | Reconstruye el índice corto, recupera una referencia tras 200 turnos, recorre 202 entradas por páginas y comprueba el aislamiento. Verifica la recuperación de preguntas antiguas, el rechazo de una copia corrupta o de otro proyecto y la conservación del destino si ya hay memoria. |
| `tests/dialogue.py` | Comprueba solicitudes de fondo y filtro en una pantalla móvil, sin llamadas al proveedor ni cambios en los archivos del proyecto. Cubre seguimiento, reinicio y reversión. Una regla CSS de prueba comprueba que un efecto persistente se informa como resultado parcial. |
| `tests/dialogue.py` con instrucciones de proyecto | El proveedor simulado intenta editar ante una pregunta de explicación. Después propone dos lecturas idénticas en una tarea de página. Se exige que el motor ejecute una sola lectura y conserve el parche pendiente de aprobación. |
| `tests/defense.py` | Interrupción de un trabajo supervisado, invalidación de aprobaciones de dos proyectos, enlace retirado tras recuperar, conservación de notas y ficheros, detección de cambios del paquete activo, revisión desde la terminal y pausa de los modelos. Cuenta las peticiones del servidor simulado para confirmar que la cuarta nunca se envía. |
| `tests/objective.py` | Verifica que un contador conserva su estado tras recargar y que el aviso solo aparece al alcanzar el umbral. Comprueba el rechazo de planes incompletos, la detección de pruebas que no validan la interacción requerida y la contención desde la pantalla móvil. |
| `tests/aceptacion.py` | 20 peticiones locales de apariencia y seguimiento. Compara el estado que devuelve DEM. |
| `tests/components.py` | Crea un contador antes de Enviar, lo mueve junto al logo, comprueba su estado, crea y retira un menú, edita la fuente en vivo y rechaza una prueba fallida. Incluye la invocación de Bash y la conexión de un botón con un comando creado en DEM Core. |
| `tests/components.py` con proveedor simulado | El servidor genera un identificador y un color aleatorios. Devuelve un módulo que monta un menú antes de `#pinForm`. La prueba abre el menú, aplica el color a Enviar y comprueba la reversión. Verifica lectura, tránsito del código, pruebas y ejecución. La comprensión lingüística de un modelo comercial o local queda fuera de este ensayo. |
| `tests/commands.py` | Comprueba escritura, persistencia, invocación, cambio y retirada de un comando. Una aprobación pendiente mantiene el texto revisado aunque ya exista otra versión. |
| `tests/studio.py` | Flujo del editor, terminal, notas, controles, historial y vista previa en seis tamaños por motor. |
| `tests/live.py`, `tests/lab_ui.py` | Dos pestañas, selección, actualizaciones en caliente, conservación de borradores, recarga, reversión, pruebas en copia y corrección simulada. |
| `tests/universe.py`, `tests/missions.py` | Fondos dibujados, foto local, efectos, comprobación de estilos, código, rutinas y recuperación. |
| `tests/interpret.py`, `tests/contracts.py`, `tests/workflow.py` | Selección del proyecto, planes incompletos, corrección, reanudación, contexto, cinco adaptadores y síntesis con proveedores simulados. |
| `tests/improve.py`, `tests/lab_core.py`, `tests/release.py` | Fallo deliberado de Rust, corrección en copia y compilación. La prueba de instalación modifica el texto de estado, conserva el ejecutable anterior y arranca la versión nueva en un directorio temporal. |

Las pruebas de navegador usan Playwright. El flujo de GitHub incluye Chromium, Firefox y WebKit. Las medidas corresponden a ventanas emuladas. El laboratorio integrado comprueba cada propuesta en 320 × 580, 360 × 800, 768 × 1024 y 1366 × 768.

## Verificación de la edición DOT

El ejecutable Linux mantiene `DEM v2.0.0`. La orden `:agenda` abre el resumen de proyectos. La secuencia de cinco mensajes sobre paleta, estrellas e intensidad se comprobó tanto en el proyecto principal como en uno llamado Faro, con un nuevo proceso por mensaje. Se ensayó la migración desde tres ediciones previas de v2.0.0, incluidas DOT y DOT Plus, con bases originales y personalizadas. Las originales incorporaron el código nuevo. Las personalizadas mantuvieron sus ediciones de Studio y DEM Core. Se conservaron las notas y, en las dos ediciones con agenda, la tarea existente.

El binario de Android usa el destino `aarch64-linux-android`, NDK r27c y API 24. Antes de formar los ZIP el empaquetador comprueba que el ejecutable integra las fuentes declaradas en `src/source.rs` y que coincide la suma SHA-256. Los archivos de configuración del usuario, la memoria y los proyectos de prueba quedan fuera de la lista de distribución.

## Integración de Android

La edición del 13 de diciembre conserva la versión v2.0.0. En Linux, `python3 -B tests/android.py --cli` usa una compilación de depuración, clientes desechables y un proyecto Rust mínimo. Con Playwright, sustituye `--cli` por `chromium firefox webkit` para incluir los recorridos en Studio. No se envían datos a proveedores comerciales. La selección y exportación de archivos utilizan el navegador. La prueba del fondo valida el envío a un cliente simulado.

Para el teléfono, extrae el ZIP de pruebas y abre `ANDROID.html`. Registra la edición de Termux, las autorizaciones, las marcas de tiempo y el consumo. La entrega durante el reposo, el comportamiento del motor de voz y la apariencia final del escritorio requieren una prueba física.

## Repetir en Linux

Para estos ensayos usa el ZIP de código. Ejecuta desde el directorio extraído. Usa Python 3 con Playwright y sus navegadores disponibles. Puedes indicar otra instalación de Chromium mediante `DEM_CHROMIUM`. Los comandos de Rust requieren el compilador y las dependencias de Cargo.

```bash
sha256sum -c --quiet SHA256SUMS.txt
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked --release
export DEM_TEST_BIN="$PWD/target/release/deus-ex-machina"
python3 -B scripts/probar_paquete.py
python3 -B scripts/bench-agenda.py "$DEM_TEST_BIN"
python3 -B scripts/probar_reinicio.py "$DEM_TEST_BIN"
python3 scripts/bench-state.py "$DEM_TEST_BIN"
python3 scripts/bench-history.py "$DEM_TEST_BIN"
python3 tests/aceptacion.py --dem "$DEM_TEST_BIN" --detalle
python3 tests/defense.py
python3 tests/commands.py
python3 tests/workflow.py
python3 tests/contracts.py
for motor in chromium firefox webkit
do
    for prueba in version agenda reasoning portrait checkpoint continuity dialogue objective components studio live lab_ui universe missions interpret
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

El ZIP aparte `DEM-v2.0.0-Pruebas.zip` incluye 68 comprobaciones del ejecutable desde Python, entre ellas los 20 casos visuales de interpretación. Son independientes de las pruebas Rust. En Termux, con DEM instalado y Python disponible, puedes usar `python /sdcard/Download/DEM-v2.0.0-Pruebas.zip --salida /sdcard/Download`. El informe JSON se puede abrir desde el cuaderno HTML del mismo paquete.

El cuaderno propone 100 casos manuales, con una selección inicial de 20. Sirven para comprobar la experiencia en tu dispositivo y las respuestas de proveedores reales. Las mediciones de navegador de esta entrega usan tamaños emulados y proveedores controlados para las pruebas que necesitan un modelo.

## Resultados locales de la edición DOT

| Área | Comprobación |
| --- | --- |
| Núcleo Rust | 65 de 65 pruebas, formato y Clippy con avisos tratados como errores. |
| Ejecutable Linux | 68 de 68 casos locales. Incluyen ocho casos nuevos de seguimiento, cambios compuestos, escritura y control de tareas. |
| Navegador | Las 15 suites pasaron en Chromium, Firefox y WebKit tras las repeticiones detalladas abajo. Se cubrieron anchos de 320 a 1440 px. |
| Distribución | Nueve pruebas del README y los paquetes. Se comprobaron las instrucciones con dos descargas del mismo nombre y con Descargas vacía. |
| Actualización | En Linux se probó la compilación optimizada, el rechazo de una propuesta obsoleta, el respaldo y el inicio de un proceso con el código modificado. |
| Agenda | Se creó y aprobó un archivo, se alteró su texto y se verificó la invalidación de los pasos dependientes. Se comprobó el aislamiento del contexto enviado al proveedor simulado. |
| Recordatorios | Un aviso de un minuto apareció a los 60,2 segundos en una pestaña visible de Chromium. Se probaron los formatos de 12 y 24 horas y el rechazo de fechas inválidas. |
| Reinicios | `scripts/probar_reinicio.py` abre y detiene el servidor de Studio en Linux. La terminal comprueba que la propuesta sigue pendiente al volver, que se escribe tras aprobarla y que se conserva el plan después del segundo reinicio. |
| Memoria | Se probó la recuperación de las tareas con prioridad, hora y motivo de bloqueo en otro espacio de trabajo vacío. |

### Resultados que requirieron repetir una prueba

Al distinguir la coincidencia parcial de un archivo que ya no contiene la frase, la prueba de agenda detectó un mensaje equivocado en los tres motores. Tras corregir el orden de la comprobación y conservar ambos diagnósticos, se repitió la agenda en los tres. En Firefox, el ensayo de dos pestañas `tests/live.py` excedió una vez el tiempo asignado. Pasó después dos veces por separado, una de ellas con registro de tiempos. Conviene vigilar esa intermitencia en CI.

### Coste de la agenda y del historial

| Consulta | Respuesta completa | Respuesta periódica |
| --- | ---: | ---: |
| Agenda de 300 tareas sintéticas | 55.404 bytes | 426 bytes |
| Historial de 4.000 turnos sintéticos | 198.683 bytes para los turnos recientes | 335 bytes sin novedades |

`scripts/bench-agenda.py` comprueba que el resumen conserva avisos, contadores y selección del paso siguiente. Solo al abrir el plan se carga la lista completa de tareas. La reducción del 99,23 % corresponde a los bytes del cuerpo de esa respuesta de agenda en el ejemplo. El resultado varía según el número de proyectos y la longitud de los textos.

`scripts/bench-history.py` usa 65 muestras por ruta. En una ejecución local de Linux con compilación optimizada, las medianas del historial fueron 0,80 ms en reposo y 1,23 ms al recuperar los turnos recientes. Se excluyen el renderizado y las llamadas a modelos.

### Alcance

Los motores funcionaron en Linux con ventanas y entrada táctil emuladas. La compilación ARM64 y el contenido del paquete se verificaron sin ejecutar el binario en un teléfono Android físico. Quedan pendientes la validación en un dispositivo real, el uso de credenciales de un proveedor real y la migración directa desde v1. Los 100 casos manuales son una guía para esa validación. Las pruebas locales de distribución no publican archivos ni ejecutan GitHub Actions.
