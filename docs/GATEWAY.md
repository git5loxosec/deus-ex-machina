# Gateway y Daemon (experimental)

Gateway reutiliza el servidor local, proyectos, memoria, planificación y
verificación de DEM. No instala servicios del sistema ni abre interfaces
de red externas.

- `dem --daemon -w 8091`: ejecuta en primer plano bajo un supervisor, como
  tmux o un servicio de usuario. Conserva el enlace privado de la sesión
  fuera de registros públicos.
- `dem --daemon-status`: consulta el estado JSON sin iniciar otro servicio.
- Ctrl+C o SIGTERM: rechaza nuevas peticiones, solicita detener los trabajos
  y espera hasta cinco segundos antes de guardar el cierre.
- Un cierre inesperado queda identificado como `interrupted`. Solo puede
  existir un Daemon por workspace. Al arrancar, identifica los trabajos
  huérfanos antes de abrir Gateway, sin interferir con proyectos que
  otra sesión sigue usando. No se repiten trabajos automáticamente.

La supervivencia al cierre de Termux, ahorro de batería o reinicio depende
del supervisor y las restricciones de Android. No se garantiza que el
proceso permanezca activo al cerrar la aplicación.

## API local

Base: `http://127.0.0.1:<puerto>/api/gateway/v1`. Envía la clave del enlace privado
en la cabecera HTTP `Authorization` con el esquema `Bearer`. Se comprueban Host,
Origin y autorización, y se respeta la autoridad de defensa.

| Método | Ruta | Resultado |
|---|---|---|
| GET | /status | Versión, estado de Daemon y tareas activas |
| POST | /projects/:id/query | HTTP 202 e identificador persistente |
| GET | /projects/:id/runs/:run | Estado, respuesta y necesidad de aprobación |

Cuerpo de la consulta: `{"query":"…"}`. HTTP 202 confirma recepción, no
ejecución ni éxito. Consulta el identificador devuelto hasta que termine.

Gateway no introduce endpoints de aprobación ni invocación directa
de comandos. Conserva las aprobaciones existentes en Studio o la terminal,
el aislamiento por proyecto y el límite de trabajos activos. No devuelve
tickets de aprobación. El modo de contención inhabilita la API.

Esta interfaz sigue en revisión experimental; no es un servicio público.

### Evidencia visual y capacidades

- GET /api/gateway/v1/projects/:id/vision: último recibo de Studio para el proyecto. El parámetro opcional client selecciona una pestaña exacta. Sin recibo devuelve unobserved; una revisión distinta o un recibo de 65 segundos o más devuelve stale. Si hay evidencia reciente, devuelve viewport, estado de escena, recuento de fallos y medidas de desbordamiento horizontal o controles fuera del viewport. Un valor nulo significa que no se observó esa prueba. Estar fuera del viewport puede ser intencional; no es una prueba de que el control esté oculto o inutilizable. No es reconocimiento de fotos, captura de pantalla ni auditoría independiente.
- GET /api/gateway/v1/projects/:id/capabilities: verificación local de integridad de Studio y resumen de capacidades de Termux:API, opciones de avisos, recibos de notificaciones y Vision. No ejecuta llamadas al dispositivo; un cliente instalado se marca unverified hasta recibir una respuesta. La aceptación por el cliente no prueba que el sistema Android mostrara una notificación.
- :vision [cliente] en la sesión actual permite inspeccionar la misma evidencia sin modelo remoto. En una terminal independiente no se comparte el estado efímero de otro proceso; usa el Gateway del Daemon en ese caso.

Al retirar la autoridad de la sesión, DEM cancela su cliente de voz en curso, invalida la revisión de wallpaper pendiente y deja de iniciar nuevos efectos locales. Un efecto que Android ya recibió puede haber ocurrido; no se promete deshacerlo.

### Proactividad y voz

- GET /api/gateway/v1/projects/:id/events consulta hasta 64 eventos actuales de la agenda persistente, incluso sin avisos Android. Indica entrega local y el estado de los recibos; no inicia tareas ni solicita la batería. La condición de carga solo aparece con una observación reciente y seguimiento habilitado.
- En `capabilities`, `notification_receipts` cuenta avisos activos aceptados por el cliente de Termux. La aceptación no garantiza que Android los haya mostrado. `pending_or_unconfirmed` cuenta envíos activos sin confirmar. Los eventos anteriores a la activación y los avisos retirados conservan su estado en la bandeja y quedan fuera de ambos contadores.
- El panel de Android permite abrir una respuesta terminada, revisar el texto a leer y solicitar reproducción en el dispositivo. Solo se usa el trabajo del proyecto actual, se omiten bloques de código y enlaces, y se limita la lectura a 900 caracteres. La voz del sistema puede procesar el texto en línea.
- El supervisor verifica el contenido del paquete activo periódicamente, incluso si no cambian sus metadatos. Si se detecta una diferencia, mantiene la contención local y exige recuperar la sesión.

### Crear una tarea sin duplicarla al reintentar

`POST /projects/:id/agenda/items` acepta solo `operation` (un ID de 16–48
caracteres, con minúsculas ASCII, dígitos y guiones) y `title` (el título
literal de la tarea). El cliente conserva el ID antes de enviar. Tras un
corte, reenvía el mismo ID y título para recibir el mismo número de tarea.
El mismo ID con otro título devuelve HTTP 409; otro ID permite crear otra
tarea con el mismo título. El Gateway ordena los envíos simultáneos por
proyecto. Un recibo confirmado se puede consultar incluso si otra tarea
mantiene el bloqueo de escritura. Una operación nueva sigue necesitando
ese bloqueo. Los IDs valen dentro de ese proyecto y se
borran al vaciar su memoria. La tarea y su recibo se guardan juntos.

Esto no reinterpreta peticiones, no dispara recordatorios ni extiende
esta garantía al endpoint general `/query`.


### Perfil de coste de inferencia (experimental)

- `DEM_COST_POLICY=free-only`: limita las rutas del router a Ollama/llama.cpp
  en loopback y OpenRouter sujeto a su consentimiento de contexto, IDs
  explícitos :free, verificación de precios y límites existentes. No permite
  Gemini, DeepSeek, MiMo, OpenAI ni Hugging Face aunque tengan clave.
- `DEM_COST_POLICY=local-only` o `DEM_LOCAL_ONLY=1`: solo modelos locales.
  Tiene precedencia el modo local. Un valor desconocido o vacío también
  restringe a local. Sin variable, o con `configured`, se conserva el
  comportamiento anterior (los proveedores configurados pueden facturar).
- El router verifica el perfil al seleccionar y antes de enviar o reintentar.
  Hugging Face sigue requiriendo autorización de facturación explícita y
  perfil configured. OpenRouter rechaza posibles secretos en ambos campos
  de texto (heurística, no garantía de detección completa).
- Se trata de política de inferencia de DEM, no de un sandbox de red o de
  facturación de comandos, plugins o servicios locales que hagan sus propias
  llamadas. Para pruebas sin red de proveedores usar local-only y centinelas
  loopback. No demuestra precios futuros de terceros.
