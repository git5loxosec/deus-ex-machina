# Arquitectura de DEM

[Inicio](../README.md) · [Guía de uso](GUIA.md) · [Pruebas](../VERIFICACION.md)

El ejecutable Rust contiene la interfaz base y sirve Studio en el equipo local. La terminal y la web comparten la misma lógica de tareas. El navegador dibuja las escenas, conserva el estado de los controles y obtiene medidas de lo que se ve. Las llamadas a modelos se hacen desde el núcleo.

## Plugins de lectura

La terminal y el análisis inicial de Studio consultan `src/plugins.rs`. El catálogo define el identificador, el proveedor, los permisos y el texto de ayuda. Las peticiones reconocidas salen del flujo de conversación antes de crear un turno. La ruta de Studio es `POST /api/projects/:id/plugins`. El servidor exige una sesión activa y la interfaz integrada para este panel.

`src/oauth.rs` gestiona el registro por proyecto, el retorno local con estado y PKCE de Google, y el flujo de dispositivo de Microsoft y GitHub. Las autorizaciones se guardan por servicio y las cuatro vistas de GitHub comparten una. El proceso admite una vinculación simultánea. Otra pestaña del mismo proyecto puede consultar el estado o cancelar.

`src/plugin_api.rs` controla las direcciones de las API, los límites de respuesta y la presentación como texto. El buscador y Maps generan enlaces. La descarga de un libro requiere una operación específica y reutiliza el lector de `src/study_books.rs`. Consulta la [guía de plugins](PLUGINS.md).

## Continuidad visual

El planificador de terminal y el de Studio consultan `src/continuity.rs` antes de iniciar una tarea. `src/visual.rs` distingue destino, fondo, efectos y capa del chat. El campo opcional `visual_scope` se guarda en la conversación de cada proyecto. Las versiones antiguas pueden aportar el destino a partir de una operación visual o de una aclaración previa.

Una continuación breve usa la petición actual. Para corregir un motivo, el motor recorre el diario a partir del turno anterior y recupera solo el identificador reconocido del fondo. Las consultas mantienen la interfaz intacta. Si una petición requiere un modelo, el núcleo indica el destino ya resuelto y contrasta la propuesta con las restricciones visuales antes de aplicarla.

El navegador dibuja el arco en `wallArt` y los efectos en `wallMotion`. La escena estática se vuelve a dibujar al cambiar el fondo o el tamaño. El comprobante de la misma revisión incluye visibilidad, intensidad de oscurecimiento, filtro y efecto. El arcoíris requiere además siete muestras del lienzo generado. Estas mediciones no cubren todos los posibles solapamientos de CSS personalizado.

## Agenda por proyecto

`src/agenda.rs` interpreta operaciones de proyecto y órdenes de tareas antes de consultar a un modelo. Cada proyecto guarda su propio plan en la tabla `prefs` de SQLite. Las transiciones se escriben en la misma transacción que el turno y su índice. Las propuestas se vinculan a la tarea por número y conservan el mecanismo de aprobación existente. Los resúmenes enviados al proveedor solo contienen contexto del proyecto activo.

`GET /api/agenda?current=ID` devuelve el progreso de cada proyecto, los avisos, el siguiente vencimiento y las tareas del proyecto seleccionado. `studio/agenda.js` solicita el resumen sin detalles durante las actualizaciones periódicas y pide la lista completa al abrir el plan. Muestra estos datos en el selector y actualiza el aviso al vencer el plazo o recuperar la visibilidad. Las lecturas de cartera se apartan del hilo asíncrono del servidor. Las órdenes del plan se envían por la misma ruta de chat que las demás peticiones.

## Continuidad y comprobación

`src/resolution.rs` resuelve respuestas breves y combinaciones de órdenes locales. `src/continuity.rs` mantiene la relación entre aclaraciones y turnos anteriores. `studio/progress.js` muestra acciones relacionadas con el resultado y separa los borradores por proyecto en memoria de la página.

La construcción del contexto de agenda incluye la tarea activa incluso cuando queda fuera del resumen de cinco pendientes. Los avisos nuevos llevan un indicador de tipo, con valor predeterminado para datos antiguos.

`src/review.rs` compara las lecturas de una ejecución, descarta repeticiones y conserva las observaciones nuevas. Para las escrituras asistidas registra qué archivo necesita comprobación e invalida la evidencia cuando vuelve a cambiar. Al finalizar contrasta las huellas SHA-256 de las revisiones con el contenido actual. El navegador aporta por separado las medidas visuales de Studio.

## Recorrido de una petición

```mermaid
flowchart TD
  T["Terminal de DEM"] --> P["Motor de tareas"]
  W["Studio web"] --> S["Servidor local"]
  S --> P
  P --> C["Contexto y destino"]
  C --> R{"Acción reconocida"}
  R -->|Sí| L["Operación local"]
  R -->|Falta el destino| Q["Pregunta pendiente"]
  R -->|Plan abierto| M["Modelo configurado"]
  M --> V["Validación del plan"]
  V --> A["Revisión y pruebas"]
  L --> E["Resultado observable"]
  A --> E
  Q --> D["Memoria del proyecto"]
  E --> D
  D --> C
```

El diagrama resume las rutas principales. Una operación local también puede requerir aprobación. Si el usuario solo pide una explicación, el plan debe respetar esa intención.

## Dónde está cada responsabilidad

| Capa | Código de entrada | Qué conviene revisar |
| --- | --- | --- |
| Android | [android.rs](../src/android.rs), [android.js](../studio/android.js) | Adaptador local de clientes fijos, lecturas breves de batería, opciones por proyecto, avisos de DOT y acciones revisables en Studio |
| Sesión | [main.rs](../src/main.rs), [web_server.rs](../src/web_server.rs) | CLI, apertura de pestaña, solicitudes, aprobaciones y acceso local |
| Tareas | [presence.rs](../src/presence.rs), [mission.rs](../src/mission.rs) | Turno activo, objetivo, correcciones, evidencia, interrupción y resultado |
| Lenguaje | [intent.rs](../src/intent.rs), [dialogue.rs](../src/dialogue.rs), [continuity.rs](../src/continuity.rs) | Peticiones directas, seguimiento de cambios, aclaraciones y destino |
| Modelos | [config.rs](../src/config.rs), [router.rs](../src/router.rs), [agent.rs](../src/agent.rs) | Proveedor, modo, respuesta estructurada y herramientas |
| Edición | [projects.rs](../src/projects.rs), [component.rs](../src/component.rs), [commands.rs](../src/commands.rs) | Versiones, módulos y órdenes propias |
| Interfaz activa | [live.rs](../src/live.rs), [runtime.js](../studio/runtime.js), [live.js](../studio/live.js) | Estado declarado, montaje, cambios en caliente y comprobaciones |
| Retratos | [portrait.rs](../src/portrait.rs), [portrait.js](../studio/portrait.js) | Interpretación, semilla, paleta, dibujo y descarga |
| Memoria | [memory.rs](../src/memory.rs), [journal.rs](../src/journal.rs), [snapshot.rs](../src/snapshot.rs), [archive.rs](../src/archive.rs) | SQLite, índice, instantánea de lectura y copias |
| Ensayos | [lab.rs](../src/lab.rs), [lab.js](../studio/lab.js), [objective.rs](../src/objective.rs) | Propuesta, copia temporal y criterios de aceptación |
| Actualización | [source.rs](../src/source.rs), [upgrade.rs](../src/upgrade.rs) | Recursos integrados, borradores antiguos, candidato y respaldo |
| Protección local | [defense.rs](../src/defense.rs), [safety.rs](../src/safety.rs) | Estado del entorno, pausas, controles y recuperación |

## Seguir tres casos por el código

### Una respuesta que llega después de reiniciar

1. En Principal, la pregunta sobre la paleta deja un turno pendiente que espera uno o dos colores.
2. La próxima ejecución vuelve a abrir la memoria del proyecto. Al recibir los valores de la paleta, el intérprete busca una pregunta pendiente compatible.
3. El nuevo turno queda enlazado al anterior. La interfaz aplica los colores y verifica elementos concretos de la pestaña.
4. Si falta la confirmación, el usuario puede distinguir un ajuste guardado de uno comprobado en pantalla.

Reprodúcelo con [continuity.py](../tests/continuity.py). Prueba también en otro proyecto para comprobar que no hereda la pregunta.

### Variantes de un retrato

El intérprete distingue una petición sobre la forma de DEM de una instrucción para escribir código o cambiar el fondo. Un retrato registra su semilla y paleta en el turno. El navegador reconstruye el lienzo de 1080 × 1080 cuando se necesita y ofrece el PNG. Un cambio de paleta solo se aplica a la variante nueva. Las imágenes previas mantienen sus parámetros.

La resolución de respuestas cortas consulta como máximo cinco turnos recientes para este caso. Puede saltar intentos fallidos de la misma afirmación. Tras cambiar de tema, una aceptación sola puede requerir aclaración. Esta ruta produce una representación simbólica y tiene un vocabulario acotado.

[portrait.py](../tests/portrait.py) comprueba que los archivos originales siguen intactos, que no se consultó un modelo para los retratos y que una propuesta posterior con destino ambiguo queda pendiente hasta la respuesta.

### Un botón que hace algo

Cuando un contador debe mostrar un aviso al alcanzar un valor, el motor identifica el destino, la etiqueta y el umbral. Prepara un módulo y un ensayo que comprueba el estado antes, al alcanzar el umbral y después. La propuesta puede revisarse antes de activarse. Al cambiar de versión, el código del módulo debe liberar los recursos asociados a su montaje.

Los [ensayos de componentes](../tests/components.py) y [objetivos](../tests/objective.py) comprueban la posición del control, la continuidad del valor tras una recarga y el momento del aviso. Los mecanismos de verificación dependen del tipo de tarea. Una función arbitraria requiere pruebas adecuadas a la función.

## Separación de los datos

| Lugar predeterminado | Contenido |
| --- | --- |
| `~/.config/dem/config.toml` | Proveedores y preferencias. La raíz puede cambiar con `XDG_CONFIG_HOME`. |
| `~/dem-workspace/projects/<id>` | Código del proyecto. `DEM_WORKSPACE` modifica la raíz del espacio de trabajo. |
| `.presence/memory.db` en el proyecto | Turnos, estado e índices de la conversación |
| `.presence/android.json` en cada proyecto configurado | Opciones de avisos, vigilancia y vibración. Los eventos y el último estado de energía usan las preferencias privadas de SQLite. |
| `.versions` en el proyecto | Revisiones de los archivos |
| `projects/dem-studio` | Fuentes de la interfaz editable |
| `projects/dem-core` | Copia editable del ejecutable y de su interfaz integrada |

Los archivos del proyecto, las notas, el historial de versiones y los permisos de una acción tienen ciclos de vida distintos. La memoria recupera antecedentes sin conceder permisos. La copia de conversaciones incluye solo parte de los datos. Consulta [qué se respalda](GUIA.md#copia-manual-de-conversaciones).

## De la propuesta al ejecutable

**Studio.** Los cambios directos de estilo pueden verse en la pestaña. Para una modificación de código, el laboratorio prepara una copia, prueba tamaños e interacciones y mantiene el borrador separado. La activación puede actualizar módulos y estilos o recargar la interfaz cuando cambia su estructura.

**Core.** La copia en `dem-core` tiene su propio historial. Guardar una fuente no altera el proceso en marcha. Compila el candidato después de probarlo, revisa el destino y conserva la copia del binario anterior. La nueva versión entra en uso al reiniciar.

**Distribución.** `Cargo.toml` define la versión del programa. El archivo `src/source.rs` indica qué fuentes se integran en el ejecutable. `packaging/archivos.txt` define qué archivos entran en la distribución de GitHub. Cambiar la primera lista requiere recompilar. Al añadir documentación suele bastar con actualizar la segunda.

## Alcance

La interfaz está diseñada para pantallas pequeñas y se adapta a escritorio. Abrir `127.0.0.1` en otro dispositivo apunta al propio dispositivo. La memoria disponible para un plan es una selección del historial. La precisión de las instrucciones abiertas depende del proveedor, del contexto y de las comprobaciones disponibles. El estado de DEM se conserva mientras se mantengan sus archivos.
