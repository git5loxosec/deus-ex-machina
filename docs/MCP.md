# Cliente MCP experimental de DEM

DEM consulta un servidor local compatible con MCP por stdio desde la terminal. La primera integración descubre y utiliza la herramienta de lectura de texto del servidor de referencia Filesystem. Cada solicitud abre y cierra su propia sesión.

## Configuración

Instala Node.js y el servidor de referencia en un directorio que administres. Versión de prueba de CI:

```bash
npm install --ignore-scripts --prefix "$HOME/.local/share/dem-mcp" @modelcontextprotocol/server-filesystem@2.0.1
export DEM_MCP_NODE="$(command -v node)"
export DEM_MCP_FILESYSTEM="$HOME/.local/share/dem-mcp/node_modules/@modelcontextprotocol/server-filesystem/dist/index.js"
```

Crea `mcp-docs` en el proyecto que quieras consultar. Para el proyecto principal con el espacio predeterminado:

```bash
mkdir -p "$HOME/dem-workspace/projects/principal/mcp-docs"
dem --no-web
```

Dentro de DEM, ejecuta `:mcp herramientas` para validar la conexión y `:mcp leer Manual.md` para leer un archivo de esa carpeta. También puedes usar `dem --project principal -q ':mcp leer Manual.md'`. La salida JSON incluye el texto, la ruta y la herramienta que lo devolvió. Usa `:mcp diagnostico` para comprobar la revisión negociada y el inventario paginado; declara `os_sandbox: false` y la confianza explícita del proceso, muestra solo las herramientas permitidas y el número de las demás, sin ejecutar ni importar sus descripciones. Si hay esquemas ambiguos, duplicados o un cursor repetido, se detiene.

## Alcance

- El comando se ejecuta por solicitud expresa en terminal. No se expone como herramienta automática del modelo ni como endpoint web. No adjunta el texto al contexto de un proveedor.
- Solo admite `read_text_file` para documentos UTF-8 de hasta 16 KiB bajo `mcp-docs` del proyecto seleccionado. Rechaza enlaces y archivos especiales. Se aplica un límite de tiempo y de respuesta, y se cierra la sesión después de cada consulta.
- Configura solo instalaciones de Node.js y del servidor que controles. El proceso hijo usa los permisos del usuario de Termux. La carpeta autorizada y la selección de herramienta acotan las solicitudes de DEM, y el proceso del servidor sigue siendo código local de confianza.
- Se usa el protocolo stdio con inicialización compatible con la revisión 2025-11-25. Este alcance cubre Filesystem y su herramienta de texto. Autenticación remota, Streamable HTTP y selección automática por el modelo quedan pendientes.

La prueba `tests/mcp_filesystem.py` usa un documento sintético y un servidor real de referencia. El paquete de DEM no distribuye Node.js ni el servidor.

DEM verifies the exact bytes of the scoped document before and after the MCP read and rejects substituted text or a concurrent change. The external server remains a trusted, explicitly configured local stdio process; this verification is not an operating-system sandbox for arbitrary servers.
