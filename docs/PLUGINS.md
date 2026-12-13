# Plugins · DEM v2.0.0

Abre **+ → Plugins** en Studio, entra desde **Ajustes** o escribe `:plugins` dentro de DEM. El encabezado identifica el proyecto que recibirá el acceso. Puedes empezar sin configurar un modelo de IA.

## Primera prueba desde el teléfono

En **Presencia** o en el intérprete de DEM prueba estas frases una por una.

```text
Busca en GitHub rust-lang/rust
Busca en Google Maps Viejo San Juan
:ruta Ponce | Rincón
```

GitHub devuelve información del repositorio en DEM. Para Maps, DEM prepara una dirección de Google que puedes revisar y abrir. La aplicación de mapas elige el itinerario. No se lee la ubicación del teléfono. Si omites el origen, Maps decide cómo solicitarlo. [Funcionamiento de Maps URLs](https://developers.google.com/maps/documentation/urls/get-started).

## Qué puedes consultar

| Escribe dentro de DEM | Resultado | Acceso |
| --- | --- | --- |
| `:github rust-lang/rust` o `:github editor language:Rust` | Datos de un repositorio o búsqueda de repositorios | Público |
| `:issues rust-lang/book` | Incidencias abiertas de ese repositorio | Público |
| `:prs rust-lang/book` | Pull requests abiertas | Público |
| `:repos` | Repositorios públicos disponibles para la cuenta | GitHub conectado |
| `:gmail is:unread` | Asunto, remitente, fecha y enlace al hilo | Gmail |
| `:drive Rust` | Archivos por nombre y opción de estudiar libros | Google Drive |
| `:gcal reunión` | Próximos siete días del calendario principal, con filtro opcional | Google Calendar |
| `:outlook viaje` | Asunto, remitente, fecha y enlace al correo | Microsoft Outlook |
| `:onedrive informes` | Archivos y carpetas | Microsoft OneDrive |
| `:mcal` | Próximos siete días del calendario principal | Calendario Microsoft |
| `:google Rust ownership` | Enlace al buscador | Sin registro |
| `:maps El Yunque` | Enlace a un lugar o búsqueda | Sin registro |
| `:ruta San Juan \| Ponce` | Enlace a indicaciones de viaje | Sin registro |

En las rutas separa el origen y el destino con una barra vertical, como en el ejemplo inicial. Con solo el destino basta `:ruta Rincón`.

Los comandos se escriben después de iniciar `dem`. También funcionan frases como «Busca en Gmail recibos», «Busca Rust en mi Drive», «Muéstrame mis repositorios de GitHub», «Consulta mi calendario de Outlook» y «¿Cómo llegar a Ponce?». Para datos privados, usa el panel o el comando exacto si tienes dudas sobre la interpretación de la frase.

Las consultas reconocidas pasan directamente al plugin. No generan un turno del modelo ni incorporan las filas a la memoria de conversación. Cada búsqueda de la API envía el filtro al proveedor correspondiente. Google Search y Maps solo reciben el texto cuando abres el enlace. Los sitios externos pueden usar la sesión que ya tenga abierta el navegador.

Hay hasta diez resultados por consulta y hasta cinco mensajes de Gmail. En GitHub se revisan las primeras treinta entradas abiertas al buscar incidencias y se excluyen las solicitudes de cambio. Si omites el filtro de correo se muestran mensajes recientes. `:onedrive` sin filtro lista la raíz. La zona horaria acompaña al evento cuando la API la suministra. Estos plugins consultan datos. No envían correos, publican código, modifican calendarios ni sincronizan archivos en segundo plano.

## Conectar solo lo que necesites

Cada proyecto tiene su propio registro de aplicación para cada proveedor. Conectar Drive deja Gmail y Calendar pendientes de tu autorización. Lo mismo sucede con los tres servicios de Microsoft. Las cuatro vistas de GitHub comparten una sola autorización. Mantén abierto DEM mientras completas el proceso. En Studio pulsa **Configurar** la primera vez y después **Conectar** en el servicio elegido.

### Google

1. Abre [Google Cloud](https://console.cloud.google.com/). Crea o selecciona un proyecto. Habilita las API que quieras utilizar entre Gmail API, Google Drive API y Google Calendar API.
2. En Google Auth Platform configura el nombre, la audiencia y los permisos. Para una aplicación externa en pruebas, agrega tu propia cuenta a los usuarios de prueba. El proveedor puede pedirte que renueves el permiso. [Guía de consentimiento](https://developers.google.com/workspace/guides/configure-oauth-consent).
3. En [Clientes](https://console.cloud.google.com/auth/clients) crea un cliente OAuth de tipo **Aplicación web** para el servidor local de DEM. Registra exactamente la URI de redirección que aparece a continuación y descarga el JSON de ese cliente.

```text
http://127.0.0.1:8976/oauth/google
```

4. En **+ → Plugins → Drive → Configurar Google**, selecciona el archivo JSON y pulsa **Guardar en este proyecto**. Puedes empezar por cualquiera de los tres servicios. Tras importarlo, protege el original y retíralo de carpetas compartidas.
5. Pulsa **Conectar**, abre la autorización en el navegador del mismo teléfono u ordenador donde corre DEM y acepta solo si reconoces el nombre y los permisos. Vuelve a Studio. El puerto local 8976 debe estar libre y el retorno espera hasta diez minutos.

Alternativa desde el intérprete de DEM, suponiendo que el archivo se llama `cliente.json` y ya está en tu directorio privado de Termux.

```text
:plugins configurar google ~/cliente.json
:plugins conectar drive
:drive Rust
```

Google solicita uno de estos permisos de lectura según el servicio elegido. [Lista oficial](https://developers.google.com/identity/protocols/oauth2/scopes) y [flujo de servidor web](https://developers.google.com/identity/protocols/oauth2/web-server).

- `gmail.readonly` permite leer el correo. DEM solicita los encabezados de la búsqueda sin descargar cuerpos ni adjuntos.
- `drive.readonly` permite consultar y descargar archivos de la cuenta. DEM descarga un libro al usar **Estudiar**.
- `calendar.events.readonly` permite leer eventos. DEM consulta el calendario principal.

El alcance de los permisos concedidos por Google es mayor que los campos que muestra la interfaz. Algunas cuentas administradas requieren la intervención de su administrador. Para distribuir una aplicación compartida, revisa los requisitos de verificación del proveedor. Nunca incluyas el JSON de tu cliente en una publicación.

### Microsoft

1. En [Microsoft Entra](https://entra.microsoft.com/) registra una aplicación para cuentas de organizaciones y cuentas personales de Microsoft. DEM usa el punto de entrada común.
2. En **Autenticación** habilita los flujos de cliente público. Añade los permisos delegados de Microsoft Graph que necesites. Outlook usa `Mail.ReadBasic`, OneDrive usa `Files.Read` y el calendario usa `Calendars.ReadBasic`. DEM solicita también `offline_access` para poder renovar la autorización.
3. Guarda el **ID de aplicación (cliente)** en el panel del servicio. Haz clic en **Conectar**, abre el enlace oficial de Microsoft y escribe allí el código temporal que muestra DEM. Comprueba la aplicación y la cuenta antes de aceptar. No necesitas un secreto de aplicación de Microsoft.

En la terminal sustituye `ID_DE_APLICACION` por tu identificador.

```text
:plugins configurar microsoft ID_DE_APLICACION
:plugins conectar outlook
:outlook reserva
```

Consulta la [configuración del cliente público](https://learn.microsoft.com/en-us/entra/identity-platform/scenario-desktop-app-registration) y el [flujo de dispositivo](https://learn.microsoft.com/en-us/entra/identity-platform/v2-oauth2-device-code). Las políticas de tu organización pueden limitar este flujo.

### GitHub

Para consultar repositorios públicos, incidencias y pull requests basta el nombre `propietario/repositorio`. Para habilitar **Mis repositorios**, abre [Developer settings](https://github.com/settings/developers), registra una **OAuth App** personal, habilita **Device Flow** y guarda el **Client ID** en DEM. Si el formulario pide una URL de retorno, usa la URL local de tu Studio, sin el fragmento privado. El flujo de dispositivo usa el código temporal.

```text
:plugins configurar github ID_DE_CLIENTE
:plugins conectar github
:repos
```

DEM no pide el permiso `repo` ni un token personal. El alcance previsto es la información pública. Si GitHub caduca la autorización, desconecta y vuelve a conectar. Consulta el [flujo de dispositivo](https://docs.github.com/en/apps/oauth-apps/building-oauth-apps/authorizing-oauth-apps#device-flow) y los [alcances de OAuth](https://docs.github.com/en/apps/oauth-apps/building-oauth-apps/scopes-for-oauth-apps).

## Estudiar un libro de Drive

En Termux instala `poppler` para PDF con texto y `python` para EPUB. Puedes hacerlo con `pkg install poppler python` en Bash.

1. Elige un proyecto y conecta Drive. Escribe `:drive Rust` o busca el título en el panel.
2. En un PDF, EPUB, TXT o Markdown pulsa **Estudiar** y después **Descargar y estudiar**. En la terminal la fila muestra el comando `:plugins estudiar drive ID` con el identificador correcto.
3. Abre **Memoria → Biblioteca de estudio** o escribe `:biblioteca`. Consulta un pasaje con `:investigar préstamos en Rust`.

Solo se indexa el documento elegido. Se admiten archivos descargables de hasta 64 MiB y hasta 16 MiB de texto extraído. Para un documento nativo de Google, exporta primero una copia a un formato compatible. Los escaneos requieren texto reconocible. Si cambia el libro, vuelve a importarlo. Las copias idénticas se reconocen por su huella.

El texto indexado queda en el proyecto aunque desconectes Drive. Para retirarlo usa **Fuentes guardadas → Quitar**. La función de síntesis de la biblioteca tiene su propio consentimiento para compartir extractos con un modelo. Revisa también la opción de contexto del proyecto en la [guía de estudio](ESTUDIO.md).

## Privacidad, desconexión y recuperación

- El registro del cliente y los permisos se guardan en archivos privados de la carpeta `.presence` del proyecto, con modo `0600`. Son datos locales sin cifrado adicional. Un proceso con los permisos de Termux podría leerlos. Conserva el proyecto en el almacenamiento privado y evita compartir su carpeta completa.
- **Desconectar** borra la autorización local del servicio. Para revocar el permiso del proveedor, entra también en la gestión de accesos de tu cuenta. Retirar el registro de aplicación exige que todos sus servicios estén desconectados. Vaciar la memoria del proyecto también elimina las conexiones locales.
- Si el proveedor te pide autorización de nuevo, puedes desconectar y volver a conectar. Termina una vinculación antes de iniciar otra. Durante la autorización, ese proyecto reserva su turno de escritura. Si se pierde la pestaña, abre **Plugins** en esa misma instancia de Studio y actualiza el estado o cancela la solicitud. En la terminal usa Ctrl+C durante la espera.
- Si una interfaz personalizada impide acceder a Plugins, inicia `dem --safe-ui --open`. Esto abre la interfaz integrada y conserva tu personalización. Usa siempre el enlace de la sesión actual.
- Los comandos y las URLs pueden quedar en la pantalla, el historial del navegador o la terminal. No introduzcas contraseñas, claves ni códigos de autorización en el chat. Abre solamente el enlace del proveedor para una solicitud iniciada por ti.

```text
:plugins desconectar gmail
:plugins desconectar drive
:plugins retirar google
```

## Prueba en el dispositivo

Comprueba el acceso público antes de registrar clientes. Después de conectar una sola cuenta, cambia de proyecto y confirma que el servicio aparece sin conectar. Vuelve al proyecto original, cancela una solicitud de conexión de otro servicio y comprueba que el primero sigue funcionando. Reinicia DEM, repite una consulta, desconecta y verifica que se vuelve a pedir acceso. Si probaste un libro, confirma que sigue disponible en la biblioteca hasta que lo retires.

## Consultas en otro proyecto

«En el proyecto Faro, busca en Gmail recibos» usa la conexión de Faro. «En el proyecto Faro, busca en mis libros bitácora» consulta su biblioteca local. En Studio se abre el proyecto elegido y se recupera el borrador que hubiera allí durante la sesión. Si dos proyectos se llaman igual, usa el identificador del que quieras consultar.

Al retirar un cliente o vaciar la memoria de ese proyecto, DEM elimina la configuración local correspondiente. Para cancelar permisos concedidos al proveedor, revisa también las aplicaciones conectadas en tu cuenta.
