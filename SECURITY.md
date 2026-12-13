# Privacidad y recuperación

[Inicio](README.md) · [Modelo de datos](docs/ARQUITECTURA.md#separación-de-los-datos)

## Qué queda en el equipo

La plantilla [config.toml.example](config.toml.example) contiene campos de clave vacíos. Al usar `:api set` en la terminal de DEM, la entrada se oculta en pantalla. Tras comprobar la conexión, la clave de Gemini se escribe **en texto sin cifrar** en `~/.config/dem/config.toml` o en `$XDG_CONFIG_HOME/dem/config.toml` si has definido esa ruta. El código de escritura usa permisos de propietario. Una variable de entorno del proveedor puede tener prioridad sobre el archivo.

Los mensajes, las notas y los proyectos quedan en el espacio de trabajo local. El historial puede contener información que hayas escrito o pegado. Conserva las copias de conversación en un lugar privado. La memoria de DEM y una copia completa del proyecto son respaldos diferentes.

| Elemento | Tratamiento al compartir |
| --- | --- |
| `config.toml.example` | Publica únicamente una plantilla limpia. |
| `config.toml`, archivos de entorno y credenciales | Déjalos fuera del repositorio, los informes y los ZIP. |
| Enlace de inicio de Studio | Es privado. Comparte una captura recortada sin la barra de dirección si necesitas explicar un problema. |
| `dem-workspace`, bases de datos, historiales y notas | Conserva los originales localmente. Usa ejemplos ficticios para reproducir un fallo. |
| Informes de aceptación | Revisa tanto las notas manuales como los mensajes de error antes de adjuntarlos. |

## Conexiones de Plugins

Los JSON de registro y autorización quedan en `.presence` con acceso del propietario, sin cifrado adicional. No publiques estos archivos ni guardes el JSON original de Google dentro de un proyecto. Los comandos de Termux o el código ejecutado con tus permisos pueden acceder a estos datos.

El plugin envía la consulta a la API del servicio elegido. La aplicación muestra los resultados sin añadirlos al historial de conversación. Estudiar un libro de Drive guarda un índice local. Desconectar una cuenta retira el permiso local. Para revocarlo en el proveedor, usa su gestión de aplicaciones. [Permisos y desconexión](docs/PLUGINS.md).

## Qué puede salir del equipo

El intérprete local resuelve algunas peticiones sin conectar un proveedor. Al activar uno remoto, sus solicitudes pueden incluir instrucciones, contexto del proyecto, fragmentos leídos y diagnósticos que hayas autorizado. Consulta la [guía de modelos](docs/GUIA.md#conectar-un-modelo). Los permisos del proceso también importan cuando ejecutas comandos, compilaciones y código personalizado. Revisa las propuestas antes de aprobarlas.

## Recuperar una sesión

- Si compartiste el enlace de la pestaña, cierra el proceso de DEM con `exit` y abre una sesión nueva. Si compartiste una clave de proveedor, revócala en ese proveedor y usa una nueva.
- Si Studio no abre después de un cambio, prueba `dem --safe-ui --open` desde Bash. Se carga la interfaz integrada. Revisa el historial y el borrador antes de volver a activarlo.
- Para consultar el estado local escribe `:defensa` dentro de DEM. `:proteger` suspende el acceso web y los trabajos administrados se marcan para su interrupción. Revisa los motivos antes de [recuperar la sesión](docs/GUIA.md#operar-y-recuperar-desde-termux).

La protección de DEM se limita a los accesos y tareas que administra. Los programas externos y el sistema operativo tienen su propio ciclo de vida.

## Comunicar un problema privado

Si el repositorio tiene habilitado el reporte privado, utiliza ese canal. Si no aparece, solicita al responsable una vía privada antes de enviar detalles sensibles. Indica versión, dispositivo, comportamiento observado y alcance con datos ficticios. No adjuntes tu configuración, enlaces de sesión ni bases de datos.
