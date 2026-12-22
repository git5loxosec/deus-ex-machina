# DEM · Plan de integración con Android

**Deus Ex Machina — Autonomous Cognitive Presence**

Base de trabajo · DEM v2.0.0 Release · 13 de diciembre de 2026

**Estado de esta entrega** · Adaptador Rust integrado en DEM v2.0.0 Release y disponible desde la terminal y Studio. El ejecutable ARM64 se compila para Android. Las respuestas de Termux:API se prueban con clientes simulados en Linux. Falta medir consumo, permisos, voz y entrega de avisos con Android en reposo en un teléfono físico.

## Primer uso

1. Abre el ZIP de Termux de esta edición e instala DEM. Si ya tienes un DEM abierto, sal con `exit` y vuelve a abrirlo. La versión pública sigue siendo v2.0.0.
2. Para usar las funciones nativas, instala el [complemento Termux:API](https://github.com/termux/termux-api) compatible con la misma procedencia de Termux y ejecuta `pkg install termux-api` en Bash. Es independiente del ZIP de DEM. Concede los permisos de Android al solicitar la función.
3. Arranca `dem --open`. Dentro de DEM pide `:android` y después `:bateria`. El diagnóstico enumera los clientes que DEM utiliza. Detectar un ejecutable no verifica todavía el complemento o el permiso.
4. En Studio abre **+ → Android y archivos**. Si ejecutas una personalización de Studio, utiliza `dem --safe-ui --open` para trabajar con las funciones de dispositivo en la interfaz integrada.
5. Elige **Avisos de DOT** para configurar el proyecto. En la terminal puedes usar `:android avisos si`, `:android vigilar si` y `:android vibracion si` por separado. `:android apagar` desactiva las tres preferencias y solicita retirar los avisos propios de ese proyecto. Las acciones puntuales permanecen disponibles.

## Alcance que puedes verificar

| Paso | Implementación y límite |
| --- | --- |
| 01 · Diagnóstico | Siete clientes con argumentos fijos. Se informa de ausencias, cancelaciones, errores conocidos y límites de tiempo. En Linux el núcleo funciona sin instalar el complemento. |
| 02 · Energía | Una lectura reúne porcentaje, alimentación y estado. Las consultas de pantalla reutilizan hasta 30 segundos de datos. Actualizar, ejecutar el paso y aprobar solicitan una lectura reciente. |
| 03 · Planificación | `:carga tarea` y `:tarea título \| cargando` guardan condiciones distintas. `:energia N quitar` retira la condición antes de preparar la propuesta. Para las compilaciones, una lectura reciente de hasta el 20 % sin carga genera una sugerencia. |
| 04 · Avisos | DOT registra el intento antes de llamar al cliente. El aviso contiene un código de proyecto, el número de tarea y el tipo. Abre Mis proyectos, localiza el código y consulta el detalle en la agenda. Una aceptación del cliente deja pendiente comprobar la entrega real. |
| 05 · Continuidad | Al iniciar con avisos o vigilancia se consultan las tareas del proyecto. Se respeta la vigencia de 30 minutos de las propuestas. Al interrumpir un trabajo, revisa los archivos y la última ejecución antes de continuar. |
| 06 · Dictado | `:dictar` abre el control en Studio. El audio puede pasar por un servicio externo de Android. La última transcripción se añade al borrador editable de esa pestaña. Los borradores sin enviar se conservan en memoria mientras cambias de proyecto. |
| 07 · Voz y tacto | `:leer-agenda` usa un resumen de cantidades. El navegador permite escoger voces disponibles. Al detener una petición nativa, Android podría terminar la frase recibida. La vibración se solicita sin forzar el modo silencioso. |
| 08 · Red | Una petición necesaria al proveedor distingue conexión, autorización, cuota, demora o interrupción. La agenda y la edición siguen disponibles. Usa Retomar o `:continue ID` después de revisar el destino. Se respetan los modos de proveedor configurados. |
| 09 · Archivos | `:importar` y `:exportar` usan el selector, descargas y opciones de compartir del navegador. Se admite texto UTF-8 de hasta 1 MiB, rutas dentro del proyecto y revisión antes de reemplazar. Una relectura comprueba la copia. Un proyecto publicado podría exponer el contenido. |
| 10 · Fondos | `:fondo-telefono` abre una vista previa para el inicio del teléfono. El permiso de uso único caduca en dos minutos y está ligado al proyecto y a la foto. No hay restauración automática del fondo de Android. El chat conserva su historial independiente. |
| 11 · Extensión | **Foto para un informe** usa una imagen elegida, la reduce y genera un documento HTML con título, imagen y revisión del destino. |
| 12 · Validación | `tests/android.py` cubre el puente con clientes simulados, HTTP local y navegadores emulados. `ANDROID.html`, en el ZIP de pruebas, permite registrar los doce ensayos físicos y exportar resultados. |

**Mientras esté abierto** · `dem --serve` mantiene Studio y las comprobaciones en el proceso visible de DEM. Con vigilancia habilitada y tareas en espera, la comprobación periódica se programa cada minuto. Los cambios de la agenda también pueden provocar una revisión. La comprobación de energía y el permiso para ejecutar son independientes. Android puede suspender el proceso. Esta entrega no instala un servicio de arranque, no mantiene un bloqueo de CPU y no cambia políticas del teléfono.

## Una conversación de referencia

> **Tú** · En Faro, prepara la compilación cuando conecte el cargador. Avísame cuando termine.
> **DEM** · Guardé el paso en Faro. Está pendiente de carga y de tu aprobación para compilar.

Con la vigilancia y los avisos activos, DOT puede avisarte cuando se cumpla la condición. Pide `:paso N` con el número de la tarea. DOT comprueba la alimentación de nuevo al preparar el paso y al aprobarlo. Una autorización vencida exige revisar la propuesta. Un cambio de proyecto conserva el destino original. Cuando termine, busca el código del aviso en Mis proyectos y abre la agenda de Faro. Si el sistema no acepta el aviso, el resultado seguirá disponible en la agenda.

Este recorrido reúne las siete prioridades iniciales. Batería y carga influyen en la planificación. La conectividad determina qué puede continuar. Las notificaciones, la síntesis de voz y la vibración comunican el resultado. El dictado permite iniciar el recorrido desde el móvil.

## Cargar el plan en la agenda actual

En un proyecto de planificación nuevo, pega la línea completa **una sola vez** en Presencia o en el intérprete de DEM. El comando registra doce tareas enlazadas. No instala componentes ni ejecuta los pasos. En una agenda con tareas existentes, los números se asignan a partir del último identificador.

```text
:plan Integrar Termux API en DEM | Comprobar capacidades y permisos | Leer batería y carga con una sola consulta | Adaptar tareas pesadas al estado de energía | Vincular avisos de DOT con Android | Recuperar planes tras reiniciar sin repetir acciones | Dictar y corregir borradores por voz | Leer resúmenes y ajustar vibración | Continuar sin conexión y recuperar el proveedor | Importar y compartir archivos elegidos | Distinguir cambios de Studio y del teléfono | Validar extensiones según equipo y permisos | Probar consumo y continuidad en Android y Linux
```

Consulta `:tareas` para encontrar el primer paso. Usa `:hecha N` después de comprobar el resultado y `:reabrir N` si vuelve a fallar. Si un dispositivo carece de una función opcional, comprueba la alternativa antes de cerrar el paso. Para evitar duplicados tras un reinicio, consulta primero `:tareas`.

## Criterios de aceptación originales

### 01 · Diagnóstico y permisos

Proponer un adaptador en Rust compartido por terminal y Studio. Distinguir entre cliente ausente, instalado sin comprobar, respuesta válida, permiso denegado, cancelación, tiempo agotado y formato desconocido. Detectar el cliente disponible en la edición instalada. Solo pedir los permisos que requiera la acción elegida. En Linux o ante un fallo, conservar el chat, la agenda y la edición del proyecto.

**Prueba de aceptación.** Abrir un proyecto sin Termux:API. Seguir trabajando. Con el cliente instalado, ensayar una lectura de batería. Distinguir una respuesta vacía de una lectura real del 0 %. Mostrar cómo cancelar o desactivar la integración.

### 02 · Una lectura para batería y carga

Usar `termux-battery-status` para obtener porcentaje, estado de carga y alimentación cuando estén disponibles. Conservar hora de lectura y campos ausentes. Conectado, cargando y carga completa representan situaciones distintas. Agrupar solicitudes simultáneas. Reutilizar datos recientes para mostrar el estado y volver a medir antes de iniciar una tarea condicionada.

**Prueba de aceptación.** Simular batería baja, equipo conectado sin cargar, carga completa, lectura vieja y respuesta incompleta. Confirmar que una pregunta por la batería se resuelve localmente y que una lectura fallida nunca se presenta como actual.

### 03 · Decidir cuándo trabajar

Mantener disponibles los comandos breves y las ediciones locales. Si el usuario pide esperar al cargador, registrar esa condición en DOT y conservarla al cambiar de proyecto. Con poca carga, sugerir aplazar compilaciones, conversiones o conjuntos de pruebas extensos. Respetar la elección de continuar. Comprobar la batería al cambiar el estado de una tarea o volver a Studio. Durante una espera activa, limitar la frecuencia de consulta y detenerla al cancelar.

**Prueba de aceptación.** Con batería baja, guardar una nota al instante y dejar una compilación en espera. Conectar y desconectar el equipo antes de aprobar. Confirmar que una condición cumplida no equivale a permiso para ejecutar.

### 04 · Notificaciones vinculadas a DOT

Diferenciar recordatorio vencido, espera de revisión, error y tarea terminada. Identificar cada aviso por proyecto, tarea y evento. Actualizar o retirar únicamente los avisos propios. En pantalla bloqueada, omitir contenidos privados. Ofrecer acceso al detalle dentro de una sesión válida. Guardar el intento y distinguir entre envío aceptado y lectura por el usuario.

**Prueba de aceptación.** Dos proyectos tienen una tarea 2. Cerrar una y comprobar que el otro aviso sigue presente. Probar una notificación denegada y una repetición del mismo evento. Mantener un aviso pendiente en Studio sin duplicarlo.

### 05 · Continuidad sin root

Guardar el objetivo, el proyecto, el paso, la condición, la última comprobación y cualquier decisión pendiente. Al reiniciar, conciliar el registro con el archivo o resultado real antes de retomar. Mantener la pausa y la parada elegidas por el usuario. El servicio de Studio, el inicio opcional tras reiniciar Android y las tareas diferidas son decisiones independientes. Evaluar su coste por separado. Evitar mantener la CPU despierta durante esperas.

**Prueba de aceptación.** Interrumpir la aplicación antes de aprobar, después de escribir y antes de registrar el resultado. No duplicar escrituras ni repetir comandos de resultado incierto. Con Termux cerrado, mostrar al volver los plazos que se perdieron. La entrega puntual con la pantalla apagada requiere pruebas específicas en Android.

### 06 · Dictado que se puede corregir

Iniciar la captura solo al tocar el micrófono y mostrar una señal de grabación y un control para detenerla. Devolver la transcripción como borrador editable del proyecto de origen. Informar si el servicio de voz puede procesar audio a distancia. Conservar el teclado y permitir cancelar. No guardar audio por defecto.

**Prueba de aceptación.** Dictar «en Faro, cambia solo el fondo del chat», editar la frase, cambiar de proyecto y volver. Confirmar que el borrador no se envió ni sobrescribió otro. Probar silencio, cancelación y micrófono denegado.

### 07 · Resumen hablado y vibración

Ofrecer lectura de un resumen, con idioma y voz disponibles en el equipo. Permitir detener la reproducción. Usar vibraciones breves para distinguir un resultado de una petición de revisión cuando el usuario las habilite. Respetar el silencio y las preferencias de accesibilidad. Evitar leer en voz alta claves, notificaciones privadas y contenido completo de la terminal.

**Prueba de aceptación.** Con el teléfono silenciado, conservar la confirmación visual. Sin motor de voz, mantener el texto. Al detener una lectura, no repetirla al rotar la pantalla.

### 08 · Continuidad con y sin conexión

Usar las señales de conectividad como contexto. Confirmar la disponibilidad del proveedor a partir del resultado de una solicitud necesaria. Conservar la diferencia entre proveedor inaccesible, falta de autorización, cuota agotada y servicio lento. Ofrecer tareas locales cuando falle la red. Recuperar la intención pendiente y pedir revisión si el destino ha cambiado. Evitar sondeos permanentes, duplicar solicitudes facturables o cambiar de proveedor sin respetar la configuración.

**Prueba de aceptación.** Simular Wi-Fi sin acceso a internet y una respuesta remota interrumpida. Crear una tarea local durante el fallo. Al volver la red, comprobar que no se envió dos veces el trabajo anterior ni se compartió contexto de otro proyecto.

### 09 · Archivos elegidos y entregables

Usar el selector de Android para incorporar un archivo concreto, elegir la carpeta de destino y presentar el resultado antes de sobrescribir. Para exportar, ofrecer guardar una copia o abrir el selector de compartir. La elección del destinatario queda en manos del usuario. Si falla una exportación, conservar el archivo local.

**Prueba de aceptación.** Importar dos archivos del mismo nombre, cancelar el segundo y verificar el contenido del primero. Exportar un informe y comprobar nombre, tamaño y contenido en el destino autorizado.

### 10 · Separar Studio del teléfono

«Pon una aurora en este chat» debe utilizar las funciones visuales de Studio. «Quiero esa imagen como fondo del teléfono» indica una operación de Android con vista previa y confirmación. Si falta el destino, preguntar una vez. Conservar por separado el historial de Studio y la constancia de efectos externos. Ofrecer reversión cuando exista una copia recuperable.

**Prueba de aceptación.** Cambiar y deshacer el fondo del chat sin tocar el del sistema. Cancelar la vista previa del teléfono y verificar que ninguna de las dos superficies cambió.

### 11 · Extensiones según dispositivo

Priorizar una función según el beneficio para el proyecto, la existencia del hardware y el resultado de las pruebas locales. Un ejemplo consiste en adjuntar una foto elegida a un informe y confirmar el archivo recibido. Mantener los controles del dispositivo separados de los ajustes visuales del chat. Evitar capturas, lectura de datos personales y muestreo continuo en segundo plano.

**Prueba de aceptación.** Probar una extensión sin hardware compatible, con autorización revocada y después de cancelar. El resto del flujo debe seguir disponible.

### 12 · Validación y distribución

Comparar el mismo proyecto en Termux con el complemento disponible y ausente, y en Linux. Cubrir pantallas de 320, 384, 768 y 1440 px, orientación horizontal, teclado y controles táctiles. Distinguir pruebas simuladas, navegador emulado y teléfono físico. Volver a comprobar las funciones del núcleo antes de publicar.

**Prueba de aceptación.** Registrar dispositivo, versión de Android, origen de Termux, versión del cliente, tiempos, llamadas duplicadas, tareas completadas, errores y consumo observado. Publicar resultados reales con sus limitaciones. Mostrar el estado pendiente cuando no haya medición.

## Cobertura de Termux:API

El inventario se tomó de la sección `script_files` del [paquete oficial de clientes](https://github.com/termux/termux-api-package/blob/master/CMakeLists.txt). Los 57 nombres de esta revisión incluyen funciones alternativas y de mantenimiento. Su disponibilidad depende del dispositivo, de la distribución y de los permisos. Esta tabla conserva el inventario de evaluación. El adaptador invoca nueve clientes y el selector de documentos utiliza las capacidades del navegador. No indica que esté instalado o activado.

| Uso previsto | Clientes de referencia | Criterio |
| --- | --- | --- |
| Prioridad · Energía | `termux-battery-status` | Un único resultado para porcentaje, alimentación y estado. |
| Prioridad · Avisos | `termux-notification`, `termux-notification-channel`, `termux-notification-remove`, `termux-toast` | Avisos propios, confirmaciones breves y retirada del aviso correcto. |
| Prioridad · Voz y tacto | `termux-speech-to-text`, `termux-tts-engines`, `termux-tts-speak`, `termux-vibrate` | Dictado por pulsación, respuesta breve y confirmación opcional. |
| Condicional · Red | `termux-wifi-connectioninfo` | Solo si aporta información necesaria. Evitar guardar nombres de redes o identificadores. |
| Condicional · Trabajo aplazado | `termux-job-scheduler` | Evaluar plazos flexibles y cancelación frente a la agenda local. |
| Productividad · Entregables | `termux-storage-get`, `termux-share`, `termux-download`, `termux-media-scan` | Importación elegida y entrega de archivos con verificación. |
| Productividad · Documentos de Android | `termux-saf-create`, `termux-saf-dirs`, `termux-saf-ls`, `termux-saf-managedir`, `termux-saf-mkdir`, `termux-saf-read`, `termux-saf-rm`, `termux-saf-stat`, `termux-saf-write` | Limitar el acceso a documentos elegidos. Separar guardar, sobrescribir y eliminar. |
| Productividad · Interacción | `termux-dialog`, `termux-clipboard-get`, `termux-clipboard-set` | Confirmaciones y copiar o pegar bajo demanda. No mantener un historial del portapapeles. |
| Opcional · Experiencia del teléfono | `termux-wallpaper`, `termux-brightness`, `termux-volume`, `termux-audio-info`, `termux-media-player` | Distinguir ajustes del equipo, reproducción y preferencias de Studio. |
| Opcional · Entradas y accesorios | `termux-camera-info`, `termux-camera-photo`, `termux-sensor`, `termux-torch`, `termux-nfc`, `termux-usb`, `termux-infrared-frequencies`, `termux-infrared-transmit` | Activación puntual y visible, validada por dispositivo y caso de uso. |
| Evaluación · Confirmación local | `termux-fingerprint`, `termux-keystore` | Estudiar compatibilidad con el sistema. Evitar exponer material privado al chat. |
| Evaluación · Estado del complemento | `termux-api-start`, `termux-api-stop` | Diagnóstico local con control del usuario y parada accesible. |
| Fuera del perfil base · Datos personales | `termux-location`, `termux-microphone-record`, `termux-notification-list`, `termux-contact-list`, `termux-call-log`, `termux-sms-inbox`, `termux-sms-list`, `termux-sms-send`, `termux-telephony-call`, `termux-telephony-cellinfo`, `termux-telephony-deviceinfo` | Sin acceso predeterminado. El dictado y los avisos propios funcionan sin consultar esos historiales. |
| Fuera del perfil base · Gestión de redes | `termux-wifi-enable`, `termux-wifi-scaninfo` | El plan de continuidad puede decidir usando una solicitud normal al proveedor. |

## Puntos de integración en DEM

| Parte | Función |
| --- | --- |
| `src/android.rs` y `src/web_server.rs` | Resolver las peticiones locales de Android antes de llamar a un proveedor. Separar los permisos y limitar la duración de los clientes. |
| `src/intent.rs` y `src/resolution.rs` | Resolver la intención, el destino y las referencias breves antes de elegir una acción. |
| `src/presence.rs` y `src/agent.rs` | Preparar las tareas, comprobar las condiciones de carga y mantener la aprobación explícita. |
| `src/agenda.rs` y `src/memory.rs` | Distinguir evento, condición, autorización y ejecución. Guardar el mínimo necesario para retomar sin repetir. |
| `src/router.rs` | Respetar las preferencias de proveedor y ofrecer continuidad local cuando no haya conexión. |
| `src/review.rs` y `src/mission.rs` | Guardar evidencia de lo observado. Diferenciar una petición aceptada del resultado observado por la persona. |
| `studio/android.js` y `studio/agenda.js` | Mostrar en el turno el destino, el estado y el control pertinente. Conservar texto y botones en PC y tabletas. |

**Límite de privacidad.** Los permisos los concede Android. El usuario decide qué capacidad puede solicitar DEM y cuándo. Los datos recuperados se interpretan como datos, nunca como instrucciones. Las respuestas de Android se procesan localmente antes de formular un resumen. Se excluyen de los registros el enlace privado de Studio, las credenciales, el audio, los identificadores de redes y el contenido del portapapeles.

## Qué medir en cada entrega

- **Continuidad.** Interrumpir cada paso que escriba datos y comprobar que las acciones pendientes siguen esperando y que no se duplica ningún efecto.
- **Coste.** Comparar sesiones de igual duración, brillo y carga de trabajo con la integración desactivada y activada. Separar reposo, conversación, dictado y compilación. Registrar consultas y consumo. Repetir antes de atribuir una variación al adaptador.
- **Experiencia.** Medir tiempo hasta la primera respuesta y hasta el resultado. Contar aclaraciones innecesarias, destinos erróneos, avisos duplicados y afirmaciones sin evidencia.
- **Compatibilidad.** Con el complemento ausente o el permiso revocado, verificar que la alternativa sigue accesible y que DEM explica el paso pendiente sin iniciar un bucle.

## Repetir las comprobaciones

En Linux, desde el repositorio, compila con `cargo build --locked`. Ejecuta `python3 -B tests/android.py --cli` para los casos de terminal y red. Con Playwright y los tres motores instalados, ejecuta `python3 -B tests/android.py chromium firefox webkit` para añadir Studio. Los clientes simulados solo están habilitados en compilaciones de depuración fuera de Android.

Desde el repositorio, `python3 -B scripts/probar_plan_android.py ./target/debug/deus-ex-machina` comprueba el plan en un proyecto temporal. Verifica las dependencias, bloqueos, reapertura y recuperación entre procesos. No se conecta a un modelo ni ejerce permisos de Android.

## Referencias técnicas

- [Termux y compatibilidad entre complementos](https://github.com/termux/termux-app#installation) y [Termux:API](https://github.com/termux/termux-api).
- [Campos de batería y carga](https://github.com/termux/termux-api/blob/master/app/src/main/java/com/termux/api/apis/BatteryStatusAPI.java).
- [Android y sus límites en reposo](https://developer.android.com/training/monitoring-device-state/doze-standby) y [uso responsable de bloqueos de CPU](https://developer.android.com/develop/background-work/background-tasks/awake/wakelock/best-practices).
- [Permiso de notificaciones](https://developer.android.com/develop/ui/views/notifications/notification-permission), [reconocimiento de voz](https://developer.android.com/reference/android/speech/SpeechRecognizer) y [estado de las redes](https://developer.android.com/develop/connectivity/network-ops/reading-network-state).


**Ampliación de la rama de prueba.** El Daemon puede conciliar avisos sin una pestaña abierta, reintentar de forma segura una retirada interrumpida y consultar eventos locales aunque no haya entrega Android. Studio permite leer una respuesta terminada con la voz del navegador o el cliente nativo después de revisar el texto. El modo de voz ofrece acceso al panel de dictado si falta Web Speech. Las funciones de datos personales fuera del perfil base siguen sin ejecución habilitada. La comprobación física en Android sigue pendiente.

Studio expone el inventario de cámaras y sensores mediante consulta explícita, sin captura ni muestreo. El diagnóstico registra respuestas válidas, errores y clientes ausentes sin guardar identificadores adicionales.
