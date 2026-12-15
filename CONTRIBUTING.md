# Contribuir a DEM

[Arquitectura](docs/ARQUITECTURA.md) · [Verificación](VERIFICACION.md) · [Publicación](docs/PUBLICAR.md)

## Licencia de las contribuciones

Las contribuciones están sujetas a la [licencia del repositorio](LICENSE). Si incorporas código de terceros, identifica su procedencia y su licencia y conserva los avisos aplicables.

## Empezar con una prueba

Describe un resultado que alguien pueda observar. Si el cambio es visual, indica qué vista y controles deben cambiar, cómo comprobar el resultado y qué archivos deben quedar intactos. Usa un proyecto de demostración y datos ficticios.

## Preparar el entorno

Para el núcleo usa Rust estable, Cargo, un compilador C y Python. Para los scripts de distribución usa Python 3.11 o posterior. Trabaja en una rama y usa una carpeta de ensayo que esté separada de tu instalación habitual.

```bash
git switch -c mejora/continuidad
cargo build --locked
(
  set -e
  lab=$(mktemp -d)
  export DEM_WORKSPACE="$lab/trabajo"
  export XDG_CONFIG_HOME="$lab/ajustes"
  export DEM_BIN_DIR="$lab/bin"
  unset GEMINI_API_KEY OPENAI_API_KEY DEEPSEEK_API_KEY MIMO_API_KEY
  ./target/debug/deus-ex-machina --open -w 8792
)
```

En este ensayo el programa usa datos de laboratorio. La carpeta de trabajo es independiente. El proceso conserva los permisos de tu cuenta.

## Comprobar un cambio

```bash
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked
export DEM_TEST_BIN="$PWD/target/debug/deus-ex-machina"
python3 -B qa/__main__.py --dem "$DEM_TEST_BIN"
python3 -B scripts/bench-agenda.py "$DEM_TEST_BIN"
python3 -B scripts/probar_paquete.py
```

Para las pruebas de navegador en Linux, crea un entorno de Python fuera del repositorio. Instala el motor o los motores que quieras probar.

```bash
python3 -m venv "$HOME/.venvs/dem"
source "$HOME/.venvs/dem/bin/activate"
python3 -m pip install -r qa/requirements.txt
python3 -m playwright install chromium firefox webkit
bash scripts/navegadores.sh chromium
bash scripts/navegadores.sh firefox
bash scripts/navegadores.sh webkit
```

Si un ensayo se interrumpe, conserva el motor, la prueba y el último paso. Repite esa prueba por separado, por ejemplo `python3 -Bu tests/live.py firefox`. Registra las dos ejecuciones. Un resultado intermitente merece seguimiento.

## Qué incluir en una propuesta

- Cambio de interpretación. Añade una petición válida, una variante ambigua y un ejemplo que deba quedar fuera del destino.
- Cambio visual. Verifica lectura y controles táctiles en 320 px, orientación horizontal, tableta y escritorio. Comprueba foco y desbordamiento.
- Persistencia. Prueba reinicio, cambio de proyecto y conservación de borradores.
- Fuentes integradas. Si añades un recurso, revisa `src/source.rs` y la lista de recursos que se sirve al navegador. Compila otra vez para ensayar las fuentes integradas.
- Distribución. Agrega alfabéticamente las rutas nuevas a `packaging/archivos.txt`. Revisa el ZIP en una carpeta vacía.
- Documentación. Explica la conducta observable y cualquier límite. Actualiza las pruebas y los ejemplos si el flujo cambió.

Antes de abrir la propuesta, revisa `git diff --cached --stat` y `git diff --cached --check`. Mantén la configuración y los datos reales fuera del cambio. Sigue la [guía de privacidad](SECURITY.md) para información sensible.
