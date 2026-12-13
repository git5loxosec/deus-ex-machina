# DEM v2.0.0 Release · Auditoría funcional

**13 de diciembre de 2026** · Android ARM64 y Linux x86-64

La revisión parte del ZIP de GitHub de la entrega de Plugins. Conserva el número de versión, el nombre del ejecutable y los datos de cada proyecto. Las comprobaciones se hicieron en espacios temporales y con datos de prueba. El paquete para Android incluye un ejecutable ARM64 compilado con NDK r27c y API 24.

## Cómo identificar esta compilación

DEM conserva la etiqueta `DEM v2.0.0`. Para distinguir esta revisión, compara la huella que devuelve `sha256sum "$PREFIX/bin/dem"` con la siguiente. Solo se aplica al ejecutable precompilado del ZIP de Android, de 9.147.632 bytes.

```text
f2442bca2eeedb8a0d64d3937fcd806ec03b89612f2eb315342e3db0875b4d01
```

## Fallos encontrados y correcciones

| Situación reproducida | Resultado tras la corrección |
| --- | --- |
| El lanzador de Termux podía fallar al abrir el navegador sin explicar qué hacer. | Con `dem --open`, el enlace aparece en la terminal y el aviso de apertura manual se muestra cuando el lanzador falla. |
| Varios procesos abren por primera vez el mismo espacio. Fallaron 5 de 30 arranques y una de 30 creaciones con el mismo nombre. | DEM coordina los cambios al catálogo y hace visible un proyecto cuando termina de prepararlo. Pasaron 30 arranques, 30 creaciones y 30 aperturas del núcleo. |
| Un proyecto llamado «DEM Core» dejaba vacío el editor del núcleo. | El nombre queda reservado. `:source` recupera una carpeta anterior vacía sin versiones. Las personalizaciones quedan intactas. |
| Siete peticiones locales de prueba terminaban en «Sin modelo configurado». | La consulta se resuelve antes de llamar al modelo. Si el servicio necesita una cuenta, DEM indica cuál conectar. |
| Un cambio de proyecto podía buscar en la biblioteca o abrir un plugin del proyecto anterior. | La terminal y Studio resuelven primero el proyecto indicado. Si el nombre es ambiguo, se pide el identificador. |
| «Crea una tarea cuando conecte el cargador: leer Rust» guardaba la condición como texto. | La agenda muestra «leer Rust» y exige el cargador conectado. La carga activa se distingue de la mera conexión. |
| Tras estudiar un libro de Drive, el panel podía tapar la biblioteca. | «Abrir biblioteca» cierra el panel y muestra la sección de lectura en Memoria. |
| Una respuesta tardía podía borrar el siguiente borrador. | Se comprueba que la respuesta siga correspondiendo al proyecto, archivo y texto enviados. Hay pruebas que intercalan una segunda nota durante el guardado. |
| «Vaciar memoria» omitía las conexiones de plugins en la confirmación. | La terminal y Studio advierten que también se retira la configuración local del proyecto. Se comprobó que un segundo proyecto conserva sus tareas. |

## Resultados reproducibles

| Área | Resultado | Qué significa |
| --- | --- | --- |
| Rust | 88 de 88 | El formato y Clippy también pasaron sin errores. |
| Navegadores | 63 de 63 tras las repeticiones | 21 recorridos por motor en Chromium, Firefox y WebKit con ventanas de móvil, tableta y escritorio. |
| ZIP de pruebas | 72 de 72 | El cuaderno importa y exporta el informe. Sus 100 casos manuales se contabilizan aparte. |
| Interpretación visual | 20 de 20 | Estados comprobados con `:ui` en conversaciones locales. |
| Lectura | 10 de 10 | PDF con texto, EPUB, títulos, páginas, carpetas, recuperación y borrado del índice. |
| Empaquetado | 13 de 13 | Incluye las instrucciones del README, los enlaces internos, el contador y la reinstalación simulada con copia anterior. |
| Procesos concurrentes | 90 de 90 | Cinco espacios nuevos por escenario, con seis procesos en paralelo. |

Las pruebas se solapan y sus cifras se presentan por separado. Se revisó el código de esta entrega durante las correcciones y se volvió a comprobar el contenido de los ZIP. Los enlaces del README apuntan al repositorio público y requieren publicar la revisión para distribuirla desde allí.

## Qué se comprobó

- Se probaron cambios de paleta, fondo, efectos visuales y desenfoque, así como la continuidad después de una reacción. También se comprobó el destino de las órdenes al volver a abrir el chat.
- Se probaron la planificación, las decisiones de aprobación y rechazo, las interrupciones, los comandos locales, las versiones de archivos y la recuperación. En el laboratorio se introdujo a propósito un error de Rust, se comprobó el fallo y se ensayó la corrección en una copia.
- Se ensayó la actualización del núcleo en una instalación temporal. Se verificaron el rechazo de una confirmación incorrecta, la detección de un cambio posterior en los archivos, la conservación de un respaldo y el arranque de la versión modificada tras aprobarla. El instalador de Linux se ejecutó dos veces para comprobar que evita copias redundantes.
- Se migraron dos entregas anteriores, cada una con y sin personalizaciones. Se conservaron notas, tareas y ediciones propias. Otros 30 procesos compartieron cinco migraciones sin una apertura fallida.
- Se probaron consultas de Gmail, Drive, Google Calendar, Outlook, OneDrive, el calendario de Microsoft y GitHub. Un servidor local simulado atendió 24 solicitudes en una copia de ensayo. Se comprobaron tres renovaciones, el reinicio, la separación por proyecto, la desconexión y la conservación de un libro. Maps y Rutas preparan enlaces.
- En Linux se probó `--open` con un lanzador de prueba que simuló éxito y error. En ambos casos, Chromium pudo abrir el enlace local y leer una nota que se había escrito desde la terminal y conservado tras el reinicio.
- La simulación de Android cubrió batería, conexión y desconexión del cargador, avisos, operaciones condicionadas y rechazo. Se probó la compilación de un proyecto Rust pequeño después de aprobar la acción.

## Incidencias durante las pruebas de navegador

En WebKit apareció un error al cerrar la página mientras se enviaban mediciones. Studio ahora cancela esas solicitudes al salir. Después de recargar en Firefox, una prueba podía evaluar la paleta de un turno anterior. El envío espera a que termine la conexión inicial y la prueba comprueba la pregunta del turno antes de leer su resultado.

Dos pruebas de Firefox superaron el límite inicial de 105 segundos con varios navegadores abiertos. Las de Studio y edición en vivo se repitieron por separado con el límite de 240 segundos del proyecto. Pasaron las seis dimensiones de Studio y la sincronización entre pestañas, incluida la recuperación tras reiniciar.

## Coste de la sincronización

En el servidor de Linux se generaron 300 tareas y, en otra prueba, 4.000 turnos. Se comparó el tamaño de las respuestas JSON que recibe una pestaña abierta.

| Consulta | Con datos completos | Sin cambios o en segundo plano |
| --- | ---: | ---: |
| Agenda de 300 tareas | 55.432 bytes | 454 bytes |
| Estado de 12 tareas | 11.583 bytes | 334 bytes |
| Página reciente de un historial de 4.000 turnos | 198.683 bytes | 335 bytes |

Estas mediciones describen los datos transferidos por el servidor local. El consumo de batería del teléfono requiere una medición en el propio Android.

## Límites y verificación en el teléfono

Las vistas táctiles se probaron en Linux. Siguen pendientes la instalación en un equipo Android físico, los permisos de Termux y Termux:API, el trabajo con pantalla apagada, el reinicio del teléfono y los inicios de sesión reales. La calidad de las respuestas de un modelo remoto puede variar. Esta auditoría funcional no garantiza la ausencia de defectos.

1. Cierra la instancia anterior con `exit`. Extrae el ZIP de Termux en una carpeta nueva y ejecuta `bash abrir.sh` desde esa carpeta. El instalador verifica los archivos y conserva una copia del ejecutable anterior cuando cambia.
2. En otra pestaña de Termux comprueba `"$PREFIX/bin/dem" --version`. Debe responder `DEM v2.0.0`. La misma etiqueta se usa en la entrega anterior. Para distinguir los binarios, ejecuta `cmp "$PREFIX/bin/dem" bin/android-arm64/dem` dentro de la carpeta recién extraída. Si coinciden, el comando termina sin mostrar diferencias.
3. Dentro de DEM usa `:android`. Prueba un proyecto temporal con una tarea condicionada a la carga, reinicia DEM y comprueba que sigue pendiente. Prueba un servicio autorizado en ese proyecto y verifica que los demás proyectos mantienen sus propias conexiones.
4. Para repetir las comprobaciones sin usar tus proyectos, extrae el ZIP de pruebas. Ejecuta `python __main__.py --salida .`, `python flujo.py --cli` y `python lecturas.py` desde su carpeta. Para la lectura de PDF instala `poppler`. El cuaderno `PRUEBAS.html` permite registrar por separado las comprobaciones manuales.
