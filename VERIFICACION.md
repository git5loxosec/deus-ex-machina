# Verificación de DEM v2.0.0

Pruebas de desarrollo en Linux x86-64 con espacios de trabajo temporales. Los ensayos con proveedores emplean servidores locales que devuelven planes controlados. La compilación de Android se inspeccionó como ELF. Queda pendiente el ensayo en un teléfono físico con Termux y con un modelo real.

## Auditoría funcional del 13 de diciembre de 2026

[Resultados, correcciones y límites de la comprobación](docs/AUDITORIA.md). Para repetir la regresión de terminal tras `cargo build --locked`, ejecuta `DEM_TEST_BIN="$PWD/target/debug/deus-ex-machina" python3 -B tests/flow.py --cli`. La misma prueba se distribuye como `flujo.py` en el cuaderno descargable.

## Plugins

- `cargo test --locked` comprueba la selección de servicio, los límites, los filtros, los permisos y la renovación. Un servidor local devuelve datos sintéticos con los formatos de GitHub, Gmail, Drive, Calendar y Microsoft Graph. El retorno de Google se prueba en una escucha local con aceptación, rechazo y estado incorrecto.
- `python3 -B tests/plugins.py chromium firefox webkit` comprueba 13 opciones, cinco tamaños de pantalla, autorización pendiente en otra pestaña, cancelación, activación de lectura en Drive y aislamiento del historial. Usa un registro de prueba y resultados simulados para los datos privados. Ejecuta los motores en serie si comparten el puerto 8976.
- Se consultaron los repositorios públicos `rust-lang/rust` y `tokio-rs/tokio` y las incidencias de `rust-lang/book` con la API de GitHub. Las consultas a cuentas reales de Google y Microsoft y el consentimiento real de los tres proveedores quedan pendientes. El [manual](docs/PLUGINS.md) explica cómo probarlos en el dispositivo.

En un ensayo adicional se usó una copia de prueba con dos transportes locales que simulaban las API y los servidores OAuth. Se completaron 24 solicitudes locales con datos ficticios. Los siete servicios con cuenta conservaron el acceso tras reiniciar el intérprete. Se probaron tres renovaciones y la descarga, el estudio y la recuperación de un libro tras desconectar Drive. Los paquetes distribuidos usan los servicios HTTPS oficiales.

Al ejecutar varios motores a la vez, una comprobación de WebKit leyó el fondo antes de completar el cambio de tamaño. Ahora se comprueban la dimensión pintada y la visibilidad antes de muestrear el lienzo. En la prueba de edición en vivo se agotó el plazo al volver a pegar el archivo completo. Para añadir una línea se coloca el cursor al final, se introduce el texto y se confirma que todo el prefijo permanece idéntico antes de guardar.

## Biblioteca de estudio

- `python3 tests/lecturas.py --dem target/debug/deus-ex-machina` genera una colección temporal y ejecuta diez comprobaciones de lectura, continuidad, recuperación y eliminación sin cambiar tus libros.
- `python3 tests/study.py chromium firefox webkit` usa un modelo local simulado para comprobar el consentimiento, las citas, la reutilización opcional y el aislamiento entre proyectos. Usa anchos de 320, 384, 768 y 1366 px.
- En Linux se necesita `pdftotext` de `poppler-utils` y Python 3. En Termux se instalan con `pkg install poppler python`.
- La consulta real al libro de Rust se puede repetir con `:investigar préstamos en Rust`, `:biblioteca actualizar` y `:biblioteca oficial no`. Al repetir la primera consulta sin conexión debe poder recuperarse el pasaje guardado.

## Pruebas disponibles

| Prueba | Comprobaciones |
|---|---|
| `tests/flow.py` | Selección de proyecto antes de consultar Maps o los libros, tareas condicionadas, notas escritas durante el guardado y acceso al núcleo. |
| `tests/reactions.py` | Reacciones locales, mensajes mixtos, preguntas pendientes, reinicio, contexto del proveedor simulado y pantallas táctiles. |
| `tests/android.py` | Clientes simulados en Linux, lectura incompleta, errores, desconexión antes de aprobar, compilación real de una caja de Rust, proyecto y avisos tras reiniciar. En Studio también comprueba voz, archivos, fotos y vistas de 320, 384, 768, 1440 y 820 px. |
| `tests/agenda.py` | Plan táctil, dependencias, confirmación, aislamiento entre proyectos, bloqueo y verificación a 320, 384, 768 y 1440 px. |
| `cargo test --locked` | 88 pruebas del núcleo, incluidos el historial, la memoria, las ediciones, los módulos, la selección de destino y la recuperación. |
| `tests/version.py` | Comprueba el lema completo en la bienvenida, el desbordamiento horizontal y la versión en terminal, título y ajustes. |
| `tests/reasoning.py` | Simula un modelo que comprueba otro archivo, una edición externa y un cierre válido. Prueba también la conversación, una capa de efectos oculta y el cambio de proyecto con un borrador en una pantalla táctil emulada. |
| `tests/portrait.py` | Comprueba el seguimiento de un autorretrato entre sesiones y la creación de una variante de color. Verifica la imagen, la descarga PNG, la ausencia de llamadas al modelo y que el proyecto no cambie. También comprueba la aclaración de un destino ambiguo con un proveedor simulado. |
| `tests/checkpoint.py` | A 320 × 640, comprueba dos páginas de doce turnos, pulsaciones simultáneas, una nota desde terminal, una tercera página de decisiones, reinicio y respuesta a una pregunta antigua. |
| `tests/continuity.py` | Comprueba que una respuesta de paleta retoma la pregunta pendiente tras reiniciar y verifica cuatro estilos. Cubre deshacer, rehacer, decisiones, hilos, búsqueda, conflictos de estilo, cancelación y seguimiento con un proveedor simulado. |
| `src/tests.rs`, memoria | Reconstruye el índice corto, recupera una referencia tras 200 turnos, recorre 202 entradas por páginas y comprueba el aislamiento. Verifica la recuperación de preguntas antiguas, el rechazo de una copia corrupta o de otro proyecto y la conservación del destino si ya hay memoria. |
| `tests/visual.py` | Reproduce el hilo del arcoíris. Comprueba el color de siete franjas, los acentos del tema, la conservación de controles y efectos, el reinicio y los tamaños 320 × 580, 384 × 686, 844 × 390, 768 × 1024 y 1440 × 900. Detecta un lienzo vacío y una sustitución propuesta por un proveedor simulado. |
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

En el teléfono, abre `qa/ANDROID.html` del repositorio o `ANDROID.html` del cuaderno de pruebas. Anota el commit con el que se compiló el binario. Un resultado sin observación se guarda en el JSON, pero no suma al recuento con evidencia. Registra la edición de Termux, las autorizaciones, las marcas de tiempo y el consumo. La entrega durante el reposo, el comportamiento del motor de voz y la apariencia final del escritorio requieren una prueba física.

## Validación de la rama de prueba

En `prueba/interpretacion-adaptativa`, la marca `[verify]` en el mensaje del commit activa los ensayos de distribución, aceptación e historial. El trabajo reutiliza la CLI de depuración de Linux, sin crear una entrega. La marca `[arm64]` añade la ejecución en QEMU con bibliotecas de Android. La marca `[lab]` activa los ensayos optativos de reparación con Cargo, instalación y respaldo en una carpeta temporal, y dos ciclos de avisos con el intervalo normal de 60 segundos. `tests/soak_android.py` usa tres proyectos con avisos habilitados y uno deshabilitado, verifica seis entregas aisladas, privacidad, retirada de un aviso y reinicio sin duplicados. Se puede usar `DEM_SOAK_SHORT=1` para ejecutar el mismo recorrido con el intervalo de prueba de un segundo. `tests/workflow.py` también compara dos ejecuciones del agente con evidencia real de archivo y proveedor simulado. Los tiempos y la memoria de Linux no representan el consumo del teléfono.

## Repetir en Linux

Para estos ensayos usa el ZIP de código. Ejecuta desde el directorio extraído. Usa Python 3 con Playwright y sus navegadores disponibles. Puedes indicar otra instalación de Chromium mediante `DEM_CHROMIUM`. Los comandos de Rust requieren el compilador y las dependencias de Cargo.

```bash
sha256sum -c --quiet SHA256SUMS.txt
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked
export DEM_TEST_BIN="$PWD/target/debug/deus-ex-machina"
python3 -B scripts/probar_paquete.py
python3 -B scripts/bench-agenda.py "$DEM_TEST_BIN"
python3 -B scripts/probar_reinicio.py "$DEM_TEST_BIN"
python3 scripts/bench-state.py "$DEM_TEST_BIN"
python3 scripts/bench-history.py "$DEM_TEST_BIN"
python3 tests/aceptacion.py --dem "$DEM_TEST_BIN" --detalle
for prueba in commands contracts workflow defense gateway gateway_restart gateway_agenda orchestration evolution
do
    python3 "tests/$prueba.py" || exit 1
done
node --test tests/voice.cjs
python3 qa/__main__.py --dem "$DEM_TEST_BIN" --salida "$(mktemp -d)"
for motor in chromium firefox webkit
do
    bash scripts/navegadores.sh "$motor" || exit 1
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

El ZIP aparte `DEM-v2.0.0-Pruebas.zip` incluye 72 comprobaciones del ejecutable desde Python, entre ellas los 20 casos visuales de interpretación. Son independientes de las pruebas Rust. En Termux, con DEM instalado y Python disponible, puedes usar `python /sdcard/Download/DEM-v2.0.0-Pruebas.zip --salida /sdcard/Download`. El informe JSON se puede abrir desde el cuaderno HTML del mismo paquete.

El cuaderno propone 100 casos manuales, con una selección inicial de 20. Sirven para comprobar la experiencia en tu dispositivo y las respuestas de proveedores reales. Las mediciones de navegador de esta entrega usan tamaños emulados y proveedores controlados para las pruebas que necesitan un modelo.

## Comprobaciones de continuidad visual

La batería de Rust incluye el aislamiento entre proyectos, el cambio explícito de destino, la recuperación de un pedido anterior después de 35 ajustes y la comparación de escenas propuestas. Las cuatro pruebas adicionales del ZIP se ejecutan sin claves ni acceso a un modelo real. Las pruebas de navegador verifican el dibujo y el caso de un proveedor que insiste en proponer una aurora. Una muestra del lienzo no permite juzgar todas las propiedades estéticas de un diseño.

En una pasada de la prueba de dos pestañas de Firefox se agotó el plazo. Al repetirla por separado pasó la sincronización, la activación de extensiones y la persistencia. En WebKit, el cambio de tamaño reveló que una pausa fija podía terminar antes del redibujado. El navegador registra ahora las dimensiones del lienzo pintado y la prueba espera a que se correspondan con la ventana antes de leer los colores.

## Resultados históricos de la edición DOT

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
