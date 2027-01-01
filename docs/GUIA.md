# DEM v2.0.0 · Deus Ex Machina

DEM v2 reúne la terminal de Termux y el entorno web de Studio. La etiqueta de esta entrega es `v2.0.0`. [Instalar o actualizar](#instalación-y-actualización) · [Verificar la versión](../VERIFICACION.md)

**Plugins** · Abre **+ → Plugins** o escribe `:plugins` dentro de DEM. Para una primera prueba sin cuenta, escribe `:github rust-lang/rust` y `:maps San Juan` por separado. Puedes conectar Gmail, Drive, Calendar, Outlook, OneDrive y el calendario de Microsoft por proyecto. [Registro de aplicaciones, permisos y ejemplos](PLUGINS.md).

**Biblioteca de estudio** · Instala `poppler` para PDF con texto y `python` para EPUB. En **Memoria → Biblioteca de estudio** puedes añadir libros desde el teléfono, contrastar temas de Rust y guardar síntesis con citas. [Cómo trabajar con libros, carpetas y fuentes oficiales](ESTUDIO.md).

**Reacciones locales** · Prueba «¡Muchas gracias, DEM!» y «Jajajaja». Si el mensaje es solo un gesto social, aparece una reacción junto a tu texto. Se guarda en el historial, sin rondas del modelo ni herramientas. Las preguntas, instrucciones y correcciones conservan su flujo habitual. Una respuesta ambigua como «ok» ante una pregunta abierta requiere interpretación.

El historial conserva la posición de lectura al recibir mensajes. La pregunta, la respuesta y la comprobación permanecen en el mismo hilo. Puedes cerrar DEM con una pregunta pendiente y retomarla en el mismo proyecto.

Escribe en **Presencia** lo que quieras construir. DEM puede crear un módulo de su propia interfaz, moverlo, editarlo y retirarlo. La propuesta incluye el destino, los requisitos y las comprobaciones. El núcleo conserva el historial, el código y las decisiones en tu espacio de trabajo.

**Si al actualizar aparece «Sesión protegida»**, abre el intérprete de DEM en Termux. Escribe `:defensa`. Algunas interfaces personalizadas antiguas carecen de una huella registrada. Para apartarla, escribe `:recuperar CONFIRMAR`, después `exit` y en Bash `dem --open`. Usa el enlace nuevo. Tus proyectos, notas y borradores permanecen en su lugar. Revisa los cambios de Studio antes de volver a activarlos.

## Agenda de proyectos

Escribe **Mis proyectos**, **Retoma el proyecto Faro** o **¿Qué tengo pendiente?**. Para comprobar que tienes la edición DOT de v2.0.0 usa `:agenda`. El [manual de la agenda](DOT.md) incluye un plan de prueba sin claves, fechas, bloqueos y recuperación.

## Android y archivos

En DEM, `:android` identifica esta edición y muestra la disponibilidad de los clientes. Elige **+ → Android y archivos** para dictar, oír el resumen de DOT, importar texto, crear informes con foto y revisar una imagen antes de solicitar el fondo del teléfono. El dictado se añade al borrador del proyecto sin enviarlo. El servicio de voz del sistema podría usar internet.

En Bash, `pkg install termux-api` instala los clientes. Comprueba la compatibilidad del complemento Android con la instalación de Termux. Los avisos y la vigilancia se activan por proyecto. Si usas una interfaz personalizada, abre la integrada con `dem --safe-ui --open` para acceder al dispositivo. Consulta [el recorrido de Android](PLAN-ANDROID.md).

## Identidad y autorretrato en el chat

La bienvenida de Presencia muestra **Deus Ex Machina - Autonomous Cognitive Presence**. Para verla con el hilo abierto, toca el logo. La versión está en Ajustes, en el título de la pestaña y en la terminal con `dem --version` o `:status`. DEM retira el rótulo automático antiguo y conserva los subtítulos que hayas personalizado.

En **Presencia**, solicita un autorretrato de DEM o escribe `:retrato` en su terminal. Puedes ampliar el resultado y guardar un PNG de 1080 × 1080 desde el chat. Para probar la continuidad, usa un proyecto de demostración, reinicia DEM y pide una variante del último retrato con otra paleta. Las versiones anteriores conservan sus parámetros.

El navegador dibuja el retrato a partir de una semilla y una paleta guardadas en la conversación. Este recorrido funciona sin proveedor, deja los archivos del proyecto intactos y conserva la apariencia del chat. Para una ilustración arbitraria se necesitaría otra capacidad. Para consultar el retrato anterior, abre el hilo correspondiente.

Si una petición ambigua lleva al modelo a proponer un cambio visual y falta el destino, DEM pregunta dónde lo quieres. Responde **en este chat** o **en mi proyecto**. La aclaración retoma el objetivo pendiente. Una acción que pide modificar tu página sigue dirigida a los archivos de esa página.

## Continuar una conversación en DEM v2

En un proyecto vacío de demostración, inicia un cambio de paleta en **Presencia** sin indicar los colores. Cuando DEM los pida, cierra la aplicación. Vuelve a abrir la misma carpeta de trabajo y el mismo proyecto. Responde con dos colores de prueba, como verde y gris: el primero se aplica al logo y a **Enviar**, y el segundo al botón **+** y al borde del compositor. Esta operación puede funcionar con el modelo desconectado.

Si cambiaste de tema antes de responder, abre **Memoria → Continuidad del proyecto → Pendientes** y pulsa **Responder** en la pregunta correcta. Usa **Todo** para localizar un turno anterior y **Ver conversación** para leer las respuestas enlazadas. Las notas y las consultas de memoria conservan la pregunta activa. Puedes añadir una nota ficticia de inventario para comprobar que la búsqueda recupera información del proyecto abierto.

La paleta admite uno o dos colores habituales, además de valores `#RRGGBB`. Con dos colores distintos se aplican en el orden indicado. La interfaz compartida de DEM conserva la paleta al cambiar de proyecto. El motor comprueba cuatro estilos del navegador que envió la petición. Si un estilo más específico impide el cambio, el resultado puede quedar parcial. Si falta la pestaña, se señala que no hubo confirmación. Usa `:ui deshacer` para volver a la revisión anterior.

## El chat y el proyecto

La elección de **este chat** o **mi proyecto** se conserva durante los ajustes del mismo hilo, incluso si reinicias DEM. Un cambio de tema o una indicación explícita puede redirigir la conversación. Cada proyecto tiene su propio historial. La apariencia de Studio se comparte entre proyectos.

En un proyecto de demostración, pide cambiar la paleta a verde y gris. Después cambia el fondo a un color sólido, consulta el estado del chat y deshaz el último ajuste con `:ui deshacer`. **Ver comprobación** muestra lo que se pudo verificar desde esa pestaña.

Para comprobar la diferencia, abre un proyecto vacío y pide un fondo para Studio. Revisa la vista activa y confirma que los archivos del proyecto no cambiaron. Puedes ajustar el fondo, sus animaciones y el filtro de conversación por separado. Una consulta de estado debe revisar el cambio existente; no hace falta aplicar otra modificación. Usa `:ui deshacer` para volver al ajuste anterior.

Las correcciones del fondo consultan los pedidos del hilo en SQLite. El navegador comprueba el lienzo y los estilos calculados sin enviar imágenes. Para el arcoíris comprueba, además, muestras de las siete franjas dibujadas. Si una regla personalizada tapa el fondo o si la pestaña no confirma el resultado, DEM puede informar que el ajuste se guardó pero no pudo verificarse en pantalla.

La actualización conserva los archivos existentes del proyecto. Consulta el historial antes de revertir ediciones anteriores.

## Continuidad entre proyectos

Crea el proyecto con `Crea un proyecto llamado Faro`. Desde Principal, prueba `En el proyecto Faro, crea una tarea cuando conecte el cargador: leer Rust`. El plan de Faro debe mostrar **Requiere cargador conectado**. Una condición de carga restringe cuándo se puede trabajar. No concede por sí sola permiso para ejecutar una orden.

Con `En el proyecto Faro, busca en Google Maps San Juan`, Studio cambia de proyecto antes de preparar el enlace. En la sesión abierta, los borradores se recuperan al volver a su proyecto. Para conservar una decisión aunque cierres el navegador, usa `:remember texto`.

`DEM Core` está reservado para la copia de trabajo que abre `:source`. Si dos proyectos comparten un nombre, indica el identificador que aparece en `:projects`. Vaciar la memoria de un proyecto elimina también su configuración local de plugins y el índice de lectura. Conserva los libros originales, las versiones y los archivos de trabajo.

## Probar desde el móvil

Haz la comprobación en un proyecto de demostración. Con la terminal y la memoria disponibles, puedes usar un menú temporal que abra ambas vistas. Revisa sus diferencias y pulsa **Probar y activar**. Abre cada vista desde el menú, regresa al chat y retira el módulo de prueba. Comprueba en la interfaz activa que el menú desapareció. El historial permite recuperar el archivo si lo necesitas.

Para señalar un elemento existente toca **+ → Señalar en DEM**, toca el elemento y completa la petición. DEM recibe el selector como referencia. En otro proyecto indica «en tu interfaz de DEM» si quieres modificar Studio. Usa «en mi página» para pedir un cambio del proyecto que tienes abierto.

Una función original en lenguaje natural necesita un modelo configurado. Prueba «En tu interfaz crea un menú llamado Matiz justo antes del formulario de notas. Debe permitir pintar de coral el botón Enviar y deshacer el cambio. Programa y prueba las dos acciones». Este es un ejemplo de petición abierta. El resultado depende del modelo. También puedes entregar código con `:modulo` o editar las fuentes directamente.

En el ZIP de pruebas extraído, `python flujo.py --cli` comprueba las consultas locales, la creación simultánea, la separación por proyecto y la limpieza de un entorno temporal. [Resultados y alcance de la auditoría](AUDITORIA.md).

## Instalación y actualización

Si DEM está abierto, escribe `exit` en su intérprete antes de actualizar. Mantén la configuración y el mismo `DEM_WORKSPACE`. El instalador comprueba la versión del ejecutable y guarda una copia del anterior cuando es diferente.

### Termux · Si DEM ya está instalado

Si ves **DEM instalado en …/usr/bin/dem**, la compilación terminó. Desde cualquier carpeta de Termux ejecuta lo siguiente.

```bash
"$PREFIX/bin/dem" --open
```

En las próximas sesiones puedes usar `dem --open`. La opción `--open` se escribe después del programa. Si el navegador no se abre automáticamente, abre el enlace privado que imprime DEM en ese mismo teléfono. Comprueba la versión con `"$PREFIX/bin/dem" --version`.

### Termux ARM64 · Instalar el ZIP precompilado

Guarda [`DEM-v2.0.0-Termux-Android.zip`](https://github.com/git5loxosec/deus-ex-machina/releases/download/v2.0.0/DEM-v2.0.0-Termux-Android.zip) en **Descargas**. Esta opción evita compilar Rust en el teléfono. Si ya tienes el ZIP extraído, entra en la carpeta que contiene `abrir.sh` y ejecuta `bash abrir.sh`.

Si conservas el ZIP, instala `unzip` con `pkg install unzip` si hace falta. Si Termux no puede leer Descargas, usa `termux-setup-storage` y concede el acceso. Pega este bloque en Bash. Busca la copia más reciente de la edición Android.

```bash
(
  set -e
  zip=""
  for f in /sdcard/Download/DEM-v2.0.0-Termux-Android*.zip; do
    if [[ -f "$f" && ( -z "$zip" || "$f" -nt "$zip" ) ]]; then zip="$f"; fi
  done
  [[ -n "$zip" ]] || { echo "Falta DEM-v2.0.0-Termux-Android.zip en Descargas"; exit 1; }
  dir=$(mktemp -d "$HOME/dem-v200.XXXXXX")
  unzip -q "$zip" -d "$dir"
  bash "$dir/abrir.sh"
)
```

### Termux · Compilar desde GitHub

Para una primera instalación desde las fuentes, ejecuta el bloque completo en Termux. La primera compilación descarga dependencias y puede tardar varios minutos.

```bash
(
  set -e
  cd "$HOME"
  pkg install git rust clang
  git clone https://github.com/git5loxosec/deus-ex-machina.git
  cd deus-ex-machina
  bash install.sh --build
  "$PREFIX/bin/dem" --version
  "$PREFIX/bin/dem" --open
)
```

Si ya clonaste el repositorio, conserva esa carpeta. Para compilar cambios, entra en ella y ejecuta `bash install.sh --build`. Si la instalación ya terminó, basta con `dem --open`. Puedes comprobar qué copia se ejecuta con `command -v dem`.

### Linux de escritorio · Compilar desde GitHub

Instala Git, Rust, Cargo y un compilador de C. En Linux de escritorio, DEM se instala en `$HOME/.local/bin` de forma predeterminada.

```bash
(
  set -e
  cd "$HOME"
  git clone https://github.com/git5loxosec/deus-ex-machina.git
  cd deus-ex-machina
  bash install.sh --build
  "$HOME/.local/bin/dem" --version
  "$HOME/.local/bin/dem"
)
```

Abre en el mismo equipo el enlace privado de Studio que aparece en la terminal. Si has definido `DEM_BIN_DIR`, usa el ejecutable `dem` de ese directorio en ambas plataformas.

### Compilar un ZIP de fuentes ya descargado

Si descargaste `DEM-v2.0.0-GitHub.zip`, extráelo en una carpeta nueva dentro de tu directorio personal. Entra en la carpeta donde están `Cargo.toml` e `install.sh`. En Termux instala Rust y Clang con `pkg install rust clang`. En ambas plataformas ejecuta `bash install.sh --build` y abre el programa con la orden indicada para tu plataforma. `CARGO_TARGET_DIR` define el directorio de compilación y `DEM_JOBS` el número de procesos. Si el ejecutable anterior es distinto se conserva una copia antes de sustituirlo. Al reinstalar un ejecutable idéntico se conserva el existente.

La aplicación se sirve en `127.0.0.1`. Abre el enlace privado que aparece al iniciar. En otra máquina, su dirección local corresponde a esa máquina. El enlace da acceso a la sesión y a las aprobaciones. No lo publiques. Se renueva al reiniciar. Con `dem --no-web` se usa solo la terminal y con `dem --serve` se inicia solo el servidor.

Al actualizar, DEM compara las fuentes con las versiones distribuidas. Actualiza las bases intactas al abrir Studio y el núcleo. Conserva las bases personalizadas como borradores. Para los recursos de inicio de una versión anterior se carga la interfaz integrada compatible con v2.0.0. Las notas y los archivos permanecen en el espacio de trabajo. Los módulos de una base personalizada anterior quedan guardados. Revisa y adapta las personalizaciones antes de volver a activarlas en la base nueva.

Si aparece el aviso de borrador antiguo, revisa las personalizaciones y usa **Ajustes → Código y versiones → Actualizar borrador a v2.0.0**. La versión anterior se conserva en el historial. También puedes escribir `:studio-base CONFIRMAR` en el intérprete para sustituir las fuentes integradas de Studio o `:core-base CONFIRMAR` para el núcleo. Compara después con la versión anterior y recupera las personalizaciones que te interesen. Guarda una copia externa de tu trabajo antes de actualizar una base modificada.

## Continuidad al cerrar Termux

DEM puede recuperar el trabajo guardado aunque el proceso deje de ejecutarse. Los proyectos y la base SQLite viven en el espacio de trabajo. Mantén la misma ubicación al actualizar. Guarda copias de tus proyectos antes de eliminar los datos de la aplicación.

| Si necesitas… | Usa… |
| --- | --- |
| Abrir el chat y trabajar también en la terminal | `dem --open` |
| Servir Studio en primer plano sin el intérprete interactivo | `dem --serve` |
| Usar solo la terminal | `dem --no-web` |
| Revisar el trabajo al volver | `:tareas`, `:objetivos` y `:pending` |

Para probarlo, deja una propuesta de archivo pendiente y cierra la sesión de prueba. Abre DEM otra vez, entra al mismo proyecto y revisa `:pending` antes de aprobar. Las propuestas pueden caducar, por ejemplo tras más de 30 minutos. Si hubo una interrupción, comprueba primero el archivo o el resultado del comando y luego usa `:continue` para replantear la tarea.

`dem --serve` necesita que el proceso siga vivo. El enlace que imprime es privado y cambia con la sesión. Si un supervisor recoge la salida del programa, trata ese registro como privado. Los recordatorios aparecen dentro de Studio y, si lo habilitas, en los avisos de Android. No hay una alarma nativa de Android que despierte el teléfono con Termux cerrado.

## Defensa del espacio de trabajo

DEM responde en dos niveles. El primero deja disponible el trabajo local. El segundo suspende la sesión cuando cambia el código activo fuera del flujo de activación o cuando lo pides tú.

| Suceso | Respuesta de DEM |
|---|---|
| El plan del modelo pide Bash, un cambio de directorio o una operación de compilación sin indicios de que lo hayas solicitado | La defensa bloquea la acción antes de ejecutarla y pasa el motivo al modelo junto con el contexto del hilo. DEM le permite hasta dos replanteamientos; si insiste, solo esa tarea termina como parcial y conserva el diagnóstico. Una autorización de ejecución sigue siendo necesaria. |
| Un modelo repite planes fuera del pedido | Se registran los bloqueos, pero no se deshabilitan globalmente los modelos. Las decisiones de autorización y protección de integridad permanecen independientes. |
| El paquete activo de Studio cambia fuera de una activación registrada o se pierde su registro | Al detectarlo, DEM suspende el acceso web, invalida autorizaciones y solicita la interrupción de las tareas que gestiona. Los borradores son independientes del paquete activo. |
| Pulsas **Ajustes → Proteger sesión** o escribes `:proteger` en el intérprete | Activa la misma contención. Los enlaces y las autorizaciones anteriores quedan retirados incluso después de la recuperación. |

### Operar y recuperar desde Termux

Estas instrucciones se escriben en el intérprete de DEM. Con el servidor en segundo plano también puedes abrir otra sesión de Termux y utilizar `dem -q ':defensa'` con el mismo espacio de trabajo.

| Instrucción | Efecto |
|---|---|
| `:defensa` | Muestra el estado y los últimos cinco eventos. El registro local guarda hasta 32 motivos y sus marcas de tiempo. |
| `:proteger` | Suspende la sesión desde la terminal, incluso si la interfaz no responde. |
| `:recuperar CONFIRMAR` | En contención, aparta el paquete activo bajo `projects/.resguardo-…-live.json` si existe, recupera la interfaz integrada y renueva las autorizaciones. Sal con `exit` e inicia `dem --open`. |
| `:reanudar-modelos CONFIRMAR` | Tras revisar los rechazos, permite volver a consultar modelos. Si había contención, primero recupera la sesión. |

Cuando una sesión carga código personalizado, las propuestas de Bash, cambio de directorio y Cargo pasan a la terminal local. Comprueba el proyecto con `:use ID`, lee `:pending` y decide con `:approve CÓDIGO` o `:reject CÓDIGO`. Para probar o instalar el núcleo desde la web, borrar proyectos o memoria, publicar y restaurar versiones, sal e inicia `dem --safe-ui --open`. Esa sesión sirve la interfaz integrada sin sustituir tu borrador.

`:approve CÓDIGO` solo confirma una propuesta pendiente que DEM pudo presentar; no puede aprobar una acción que la defensa ya rechazó ni recuperar una autorización invalidada por contención. Si el modelo no corrige su plan, el turno conserva el bloqueo y puedes retomarlo con `:continue ID` tras corregir el pedido. `:reanudar-modelos CONFIRMAR` solo existe para instalaciones antiguas que guardaban una pausa global por estos rechazos; la primera ejecución de esta versión la retira y conserva bloqueadas las acciones no autorizadas.

La protección cubre los accesos y tareas que administra DEM. La huella SHA-256 permite detectar diferencias en el paquete local. Este control depende de la integridad del propio registro y de los permisos de la cuenta de Termux. El código que activas es de confianza y puede acceder a los recursos disponibles en Studio. Suspender una tarea conserva los efectos que ya produjo. La supervisión funciona mientras DEM está en ejecución.

## Conectar un modelo

En el intérprete interactivo ejecuta `:api set` para configurar Gemini mediante entrada oculta. `:api` comprueba el primer proveedor activo y explica por qué no hay uno disponible. Para otros proveedores revisa `~/.config/dem/config.toml` y `config.toml.example`. Configura un modelo disponible y reinicia DEM. No compartas claves ni las pegues en el historial de comandos.

```toml
[providers.local]
enabled = true
endpoint = "http://127.0.0.1:11434"
model = "qwen2.5-coder:1.5b"
```

Los proveedores remotos respetan las variables de coste y consentimiento. **OpenRouter** solo admite rutas gratuitas comprobadas; habilita `[providers.openrouter]`, configura `model` con un ID exacto `:free` o, si usas `auto`, define `DEM_OPENROUTER_FREE_MODELS` como una lista separada por comas de IDs `:free` del catálogo actual. Así puedes seleccionar modelos gratuitos disponibles como GLM, Nemotron o Gemma sin depender de nombres comerciales que pueden cambiar. DEM vuelve a comprobar precio, cuota y respuesta en cada envío y no permite fallback a modelos de pago. Para permitir que el contexto del proyecto salga del dispositivo, define también `DEM_OPENROUTER_SHARE_PROJECT_CONTEXT=1` y usa `DEM_COST_POLICY=free-only` (o `configured`). La clave puede estar en `OPENROUTER_API_KEY` o en `config.toml`.

**NVIDIA NIM** usa la API compatible con OpenAI. Habilita `[providers.nvidia]`, pega en `model` el ID exacto disponible en tu cuenta, y proporciona `NVIDIA_API_KEY` o `api_key` en `config.toml`. El período de prueba/créditos puede agotarse o tener límites; para no asumir que seguirá siendo gratuito, DEM solo lo habilita con `DEM_COST_POLICY=configured`.

**Google AI Studio** ya está integrado como Gemini. Habilita `[providers.gemini]`, elige un modelo disponible en AI Studio y proporciona `GEMINI_API_KEY` o `api_key` en `config.toml`. `:api set` configura Gemini mediante entrada oculta.

**Hugging Face** puede generar cargos y permanece deshabilitado salvo que habilites `[providers.huggingface]`, uses `DEM_COST_POLICY=configured` y definas `DEM_ALLOW_PAID_HF=1`. La clave se puede leer de `HF_TOKEN` o de `config.toml`; el adaptador fija el destino y el modelo indicados en `config.toml.example`. `DEM_LOCAL_ONLY=1`, `DEM_COST_POLICY=local-only` y valores de política desconocidos bloquean los proveedores remotos.

**Automático** intenta los proveedores configurados en orden. **Un modelo** usa el primero. **Consenso** consulta a varios y pide una síntesis. **Agente** exige inspección previa a la edición y puede pedir comprobaciones adicionales. El sistema valida el plan y puede solicitar una corrección si falta una acción, hay un parche ambiguo o el modelo intenta resolver una función nueva cambiando únicamente la apariencia.

El contexto del modelo puede incluir tu petición, notas, resúmenes, nombres de archivos, fragmentos leídos, selectores de la interfaz, módulos montados y medidas de pantalla. El inventario de selectores omite los valores de las entradas y los mensajes del historial. La memoria del proyecto es una fuente de contexto independiente. La salida de Bash y Cargo se comparte cuando autorizas ese paso. Evita incluir secretos en las instrucciones o en los proyectos.

## Si el modelo repite una lectura

Cuando el modelo propone la misma consulta de nuevo, DEM le señala la evidencia disponible y le pide un paso distinto. Tras dos oportunidades de corrección, si persiste la repetición, el motor indica que el resultado es parcial. Para consultas o explicaciones sobre el fondo o el cristal, el motor rechaza las propuestas de edición que detecta fuera de la petición.

## Cómo se comprueba una petición

1. El motor decide si la petición corresponde a Studio, al núcleo, al proyecto o a una orden local. Separa condiciones y conserva las etiquetas entre comillas. El contador local entiende un umbral de 1 a 100 en cifras y expresiones habituales en español. Si detecta una condición sin resolver, delega la petición completa al planificador.
2. Con un modelo conectado, el planificador recibe las partes del objetivo y las observaciones recientes. Para un módulo con varias partes debe asociar comprobaciones a cada una. DEM puede pedir una corrección si falta alguna.
3. En la copia de prueba se ensayan interacciones con datos temporales. El contador se prueba desde cero hasta un toque después del umbral. Las peticiones a la terminal y a la navegación se simulan en esa copia. El laboratorio contrasta los resultados con los criterios del motor antes de ejecutar la prueba que escribió el módulo.
4. La pestaña de origen confirma la revisión y los módulos cargados. El detalle de la tarea diferencia lo comprobado y lo que todavía requiere validación. Una comprobación que propone el modelo solo acredita lo que mide, por lo que conviene revisar los criterios de las tareas originales.

## Crear funciones en vivo

Una petición nueva puede generar una acción `studio_module` o un parche sobre los archivos del proyecto. El modelo puede usar cualquier selector CSS único del documento disponible durante el montaje. Las posiciones son `before`, `after`, `prepend`, `append` y `replace`. Para elementos que todavía no existen, puede montar en un contenedor estable y observar sus cambios, o editar la función que construye la vista. Las pruebas protegen la presencia y la accesibilidad de los controles esenciales.

### Ejemplo programable sin modelo

Copia esta línea completa en el chat o en el intérprete de DEM. Crea una función que muestra una sucesión numérica y recuerda el estado en el navegador. El módulo se coloca antes del formulario de notas. La prueba genera dos términos y comprueba el resultado.

```text
:modulo {"name":"serie","target":"#pinForm","placement":"before","css":":host{display:flex;align-items:center;gap:12px}","code":"const b=document.createElement('button'), out=document.createElement('output'); b.type='button';b.textContent='Siguiente';let [a,c]=state.get('par')||[0,1];out.textContent=a;b.onclick=()=>{[a,c]=[c,a+c];state.set('par',[a,c]);out.textContent=a};root.append(b,out);","test":"const b=root.querySelector('button'); b.click(); b.click(); assert(root.querySelector('output').textContent==='1','Resultado distinto');"}
```

En el navegador usa **Probar y activar** y abre **Memoria**. Para cambiar de destino utiliza `:mover serie after #pinForm`. Retira el archivo con `:quitar serie`. En el intérprete una propuesta se guarda con `:approve CÓDIGO` en el proyecto correcto. Puedes probar el borrador en el navegador antes de activarlo. La orden manual `:activate N` en DEM Studio activa directamente la versión N.

### Interfaz para programar

El cuerpo `code` se escribe dentro de una función síncrona `mount` de un módulo ES. Puede crear DOM y usar JavaScript normal, temporizadores, eventos, gráficos o cálculos. Las operaciones siguientes son auxiliares.

| Recurso | Uso |
|---|---|
| `root` y `anchor` | Contenedor del módulo y nodo de referencia. El estilo `:host` se expande al contenedor del módulo. |
| `state.get(clave)` y `state.set(clave, valor)` | Estado JSON asociado al nombre del módulo y al origen del navegador. Persiste al mover o recargar. Puede perderse al cambiar de puerto, perfil o dispositivo. |
| `signal` | Permite retirar eventos con `{signal}`. Devuelve una función de limpieza para temporizadores, observadores y cambios fuera de `root`. |
| `ui` | Incluye `inspect`, `style`, `scene`, `theme`, `apply`, `undo`, `redo` y otras operaciones en `live.js`. |
| `navigate(vista)` | Abre `presence`, `terminal`, `code`, `preview` o `memory`. |
| `ask(texto)` | Envía una petición al motor de DEM si no hay otra tarea, revisión o borrador pendiente. |
| `run(orden)` | Propone una orden real de Bash para revisión en el proyecto activo. |
| `notify(texto)` y `preview` | Avisos y detección del modo de vista previa. |
| `checks` | Lista opcional de condiciones de un módulo. Cada entrada contiene `part` (desde 1), `selector`, `click`, `expect` y `value` de texto. Admite `text`, `count`, `checked`, `value`, `open` y `event`. |
| `test` | Cuerpo de una prueba asíncrona con `root`, `anchor`, `assert` y `events`. En la copia se simulan las llamadas a la aplicación y se registran sus argumentos. |

Los módulos del modelo incluyen una prueba de interacción. La prueba es opcional en `:modulo` manual. El laboratorio usa una copia en cuatro tamaños y comprueba montaje, desbordamientos y controles esenciales. El código de la copia se ejecuta en el navegador. Revisa el código que vas a activar, que tendrá acceso a la interfaz y a sus datos. Revisa las operaciones reservadas a la terminal en «Defensa del espacio de trabajo».

- **Probar y activar** guarda y carga la propuesta revisada si supera los ensayos y la base sigue siendo la misma. DEM espera la confirmación de la pestaña, incluidas la revisión y la lista de módulos. Si aparece **Resultado parcial**, comprueba la vista. Puede haberse activado sin recibir confirmación completa.
- **Probar en copia** mantiene la propuesta separada. Al autorizar compartir fallos, DEM puede enviar diagnósticos al modelo y probar como máximo una corrección después del diagnóstico. Revisa después el resultado antes de publicarlo.
- **Guardar solo borrador** deja el cambio en el editor para revisarlo después. En **Código → Activar** comprueba las diferencias de toda la versión.
- **Revertir** recupera el código activo anterior. El historial del editor y el estado activo son independientes. `:ui deshacer` revierte una operación visual. Si el código activo impide abrir la aplicación, utiliza `dem --safe-ui` o `:reset-ui` en el intérprete. Esta última orden recupera la interfaz integrada y restablece su apariencia.

La copia editable `dem-studio` contiene las fuentes de la interfaz, entre ellas `index.html`, `studio.css`, `studio.js`, `release.js`, `portrait.js` y los archivos de `modules/`. Se pueden editar directamente con `:studio` o desde **Código**. `:editar archivo texto único => reemplazo` prepara un parche literal. `:js`, `:css` y `:html` permiten insertar bloques con nombre. Los módulos, la extensión y los estilos se actualizan sin recargar toda la página. Los cambios en la estructura de inicio pueden recargar la vista una vez guardados los borradores.

Puedes elegir un fondo integrado o cargar una imagen de prueba desde el selector de archivos. En ese caso, la imagen queda en el dispositivo.


## Comandos propios en la terminal

Desde Presencia o el intérprete puedes pedir **Crea en tu terminal un comando «directorio» que ejecute «pwd»**. Se abre DEM Core y se propone `commands/directorio.sh`. Al aprobar el archivo se registra la orden. Su código se puede editar sin recompilar ni reiniciar.

Después pide **Crea un botón «Lugar» en tu interfaz junto al logo que ejecute mi comando «directorio»**. Aprueba la activación tras revisar el código. Al tocar Lugar, la función llama a `ask(':ejecutar directorio')`. Se presenta la orden que corresponde a la versión actual del archivo. El directorio de trabajo es el del proyecto activo y puede haberse cambiado con `:cd`. Revisa el texto en el intérprete local de DEM con `:pending` y autoriza allí la ejecución.

| Instrucción | Resultado |
|---|---|
| `:comando directorio pwd` | Escribe o sustituye la definición tras revisar el parche. |
| `:comandos` | Lista las definiciones disponibles. |
| `:ejecutar directorio` | Lee la versión actual y muestra la orden para aprobar. La propuesta conserva ese texto aunque se cambie la definición después. |
| `:eliminar-comando directorio` | Propone retirar el script. Los botones que lo invoquen deberán adaptarse o retirarse por separado. |
| `:run pwd` | Prepara una orden puntual de Bash. |
| `:cd @` | Vuelve al directorio del proyecto. |
| `:shell` | Abre Bash interactivo desde el intérprete local. Las órdenes introducidas allí se ejecutan directamente. Usa `exit` para regresar a DEM. |

El intérprete local y el chat reconocen peticiones sencillas. Para scripts de lógica nueva usa un modelo o aporta el contenido del script. Las órdenes supervisadas de Bash usan los permisos del proceso, con un límite de 120 segundos y salida limitada. Pueden cambiar archivos fuera del proyecto. Las versiones de las fuentes de DEM no revierten esos efectos.

## Mejorar el núcleo Rust

Usa `:improve Añade la palabra LABORATORIO al final de la respuesta de :status y prepara una prueba` con un modelo, o `:source` para abrir la copia editable de DEM Core. Los cambios de esta copia pertenecen a su propio historial. El directorio `studio/` de DEM Core contiene las fuentes que se integrarán en el próximo ejecutable. El proyecto `dem-studio` controla la interfaz activa.

1. En Termux instala `rust` y `clang` si vas a compilar. La primera compilación puede descargar dependencias y requiere espacio libre. Revisa el parche y las pruebas. Usa **Probar en copia** para ensayar en un directorio temporal. Si habilitas compartir fallos y corrección automática, autorizas como máximo una corrección con un nuevo ensayo. Cargo puede ejecutar código con los permisos reales de Termux.
2. Guarda la propuesta validada. Desde DEM Core puedes solicitar `:core check`, `:core test` o `:core build`. Para preparar la instalación usa `:core release`. Tras aprobar se ejecutan pruebas, compilación optimizada y comprobación de versión.
3. Pulsa **Revisar instalación** al terminar, antes de iniciar otra tarea del núcleo. DEM contrasta las huellas del código y del ejecutable con la propuesta aprobada. Si utilizas una ruta de instalación propia conserva `DEM_BIN_DIR`.
4. **Instalar para el próximo inicio** conserva una copia `dem.bak-…` junto al ejecutable. Sal de DEM con `exit` y ejecuta `dem --open` desde Bash. El proceso nuevo usa el núcleo actualizado. Si no arranca, restaura la copia o reinstala la distribución.

En una instalación manual, tras probar el código en el directorio de DEM Core puedes usar `DEM_JOBS=1 bash install.sh --build`. El paquete incluye el proyecto Rust y sus pruebas. La aplicación respeta los permisos del sistema, el navegador y el entorno de ejecución.

## Memoria y continuidad

En la instalación predeterminada cada proyecto conserva su historial en `~/dem-workspace/projects/`. Las conversaciones se guardan en SQLite. Al abrir una base antigua, DEM reconstruye el índice del texto existente, un turno a la vez. Los nuevos turnos y su índice se guardan en la misma transacción. No hay un número fijo de turnos a partir del cual se borre el historial. La memoria necesita espacio libre. El borrado manual, una pérdida de datos de Termux o un archivo dañado pueden causar pérdida de información. Los mensajes ya recortados por versiones anteriores conservan ese límite.

El modelo recibe una selección de datos cuando hace falta consultarlo. Puede incluir hasta 16 notas fijadas de 320 caracteres, cinco fragmentos recientes, seis coincidencias históricas, seis decisiones, cuatro tareas pendientes, tres cambios y dos referencias recientes. Al reanudar, recibe el objetivo original, la última pregunta y hasta doce partes del hilo. El buscador consulta el texto guardado de los mensajes y devuelve hasta ocho coincidencias por consulta. La vista **Todo** se recorre por páginas de diez. Las órdenes locales y los turnos con salidas de terminal no se añaden al índice de conversación.

En una petición abierta, la calidad de la interpretación sigue dependiendo del modelo. Los mensajes admiten hasta 24.000 bytes. Las respuestas finales se limitan a 16.000 caracteres y las salidas de herramientas tienen límites propios. No guardes contraseñas ni credenciales en el chat. Un recuerdo aporta contexto y no aprueba operaciones.

| Intérprete | Uso |
|---|---|
| `:projects`, `:new nombre`, `:use id` | Crear o cambiar de proyecto. |
| `:contexto`, `:recordar tema` | Resumir el proyecto o recuperar referencias por tema sin llamar al proveedor. |
| `:respaldo-memoria`, `:restaurar-memoria ID` | Crear una copia local o leerla desde el intérprete en un espacio vacío. |
| `Crea una página con el título «Inventario» y el contenido «Faltan dos cajas.»` | Guarda y comprueba una página en el proyecto actual sin usar un modelo. Las comillas conservan la puntuación del contenido. |
| `:respaldo-workspace`, `:restaurar-workspace ID` | Copia local de páginas, bloques, revisiones y relaciones. Solo restaura en un Workspace vacío del mismo ID de proyecto. |
| `:remember texto`, `:memory`, `:find tema`, `:forget N` | Fijar, consultar, buscar o retirar notas. |
| `:mapa tema`, `:files`, `:read ruta`, `:search texto` | Explorar el proyecto sin enviar órdenes a Bash. |
| `:objetivos`, `:responder ID texto`, `:continue ID` | Recuperar o aclarar una tarea interrumpida. |
| `:history`, `:pending`, `:approve CÓDIGO`, `:reject CÓDIGO` | Consultar pasos y resolver una propuesta en su proyecto. |
| `:stop` | Detener una tarea de este proceso. |
| `:status` | Ver el estado de la sesión. |
| `:espacio` | Leer el espacio libre del volumen del proyecto, sin ejecutar comandos ni consultar un modelo. |

En la web abre **Memoria → Misiones** para consultar objetivos o rutinas. Los disparadores automáticos de las rutinas se limitan a operaciones visuales locales reversibles. El código nuevo y la ejecución de Bash conservan la revisión del usuario. Si Android termina el proceso, DEM conserva el trabajo escrito y marca las tareas interrumpidas. Revisa lo que ocurrió antes de reanudar.

### Copia manual de conversaciones

1. En el intérprete de DEM, selecciona el proyecto y ejecuta `:respaldo-memoria`. Aparecen un identificador y una ruta. Copia ese archivo a un lugar privado fuera del dispositivo si quieres conservarlo ante una avería. El archivo contiene texto legible y no está cifrado.
2. Para recuperar en otro espacio sin alterar el actual, abre una carpeta de trabajo nueva con `DEM_WORKSPACE="$HOME/dem-recuperado" dem --no-web` desde Bash. Selecciona un proyecto vacío del mismo identificador. Para el proyecto inicial el identificador es `principal`.
3. Coloca el archivo con su nombre original en la carpeta `.presence` del proyecto de destino. En el ejemplo sería `$HOME/dem-recuperado/projects/principal/.presence/`. En el intérprete, ejecuta `:restaurar-memoria ID` con los 16 caracteres que imprimió DEM. Comprueba `:contexto` y `:recordar tema`.

La copia incluye texto del chat, notas, decisiones y relaciones entre preguntas y respuestas. Excluye archivos del proyecto, diseño global, rutinas, salidas de terminal y autorizaciones. La restauración comprueba el identificador del proyecto, el recuento y la suma SHA-256. Si falla, se revierte la operación. Solo restaura copias propias de confianza. Al vaciar la memoria se conservan las copias manuales hasta que las elimines por separado.

El respaldo de memoria no incluye Workspace. Para guardar sus páginas, bloques, revisiones, jerarquía y relaciones usa `:respaldo-workspace`. La copia se guarda como `workspace-ID.json` dentro de `.presence`. Colócala en esa misma carpeta de un Workspace vacío del mismo proyecto y ejecuta `:restaurar-workspace ID`. La copia es privada y no está cifrada. No transfiere cuentas ni el permiso de compartir fragmentos con un modelo. La restauración no fusiona ni sobreescribe documentos existentes.

## Límites y pruebas

Studio acepta hasta 96 módulos y un paquete activo de hasta 10 MiB. Los nombres admiten minúsculas latinas, dígitos y guiones. Las herramientas de texto admiten 1 MiB por archivo, hasta 12.000 archivos visibles y 32 MiB por versión. Se conservan hasta 30 versiones. El historial de tareas es independiente. La planificación habitual tiene un límite de ocho rondas y 18 acciones.

Consulta [VERIFICACION.md](../VERIFICACION.md) para reproducir las pruebas. Para compilar desde fuentes usa `cargo build --locked`. El script `scripts/build-android.sh` permite preparar Android ARM64 en una máquina Linux con el destino Rust y el NDK correspondientes.

### Pausa de diagnóstico

Ante un primer fallo de planificación de un cambio, DEM conserva el diagnóstico y exige una lectura nueva antes de aceptar otra propuesta de edición. Si falla el anclaje de un parche en un archivo existente, la lectura o comprobación debe corresponder a ese archivo, no a uno ajeno. Una prueba de Cargo o del laboratorio que realmente falla ya aporta diagnóstico; ninguna prueba fallida autoriza instalar un ejecutable. Si hay un segundo fallo sin completar ese objetivo, la ejecución se detiene y conserva las versiones y verificaciones registradas. Retomar un objetivo conserva su contador entre ejecuciones. Al alcanzar el límite, Retomar solo recupera el diagnóstico anterior sin otro envío ni cambio. Un objetivo nuevo conserva un presupuesto independiente. Si solo hubo un fallo, antes de otra propuesta de edición se exige inspeccionar el estado actual. Las consultas, permisos y fuentes de estudio conservan sus reglas existentes.
