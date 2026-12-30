# HCE-NX: operaciones literales verificadas (V15)

Ruta neuro-simbólica opt-in: `DEM_HCE=1`, `DEM_HCE_NX=1`, política local-only.
No requiere un modelo cargado, ni modifica los modos single/ensemble, Studio, DEM Core,
reanudaciones, objetivos de agenda o el protocolo general. No concede permisos nuevos.

Ejemplos del contrato acotado:

- `Edita datos.ini: reemplaza mode=slow por mode=fast y conserva limit=9. Comprueba el resultado.`
- `Create notes.txt with content: "first line\nsecond line". Verify the result.`
- `Crea log.txt con una sola línea: ESTADO=LISTO. No modifiques otros archivos.`
- `Lee el archivo datos.ini y dime el valor de MODE. Solo consulta, no cambies nada.`

Las asignaciones sin comillas son átomos; en reemplazos se requiere una línea exacta.
Para cadenas con espacios, Unicode o saltos de línea, se permiten literales JSON
entre comillas dobles. La gramática debe consumir toda la petición; una petición
compuesta, histórica o no reconocida continúa por las rutas anteriores, no se
interpreta parcialmente. La lectura exige una única línea de clave exacta y
registra evidencia mediante read_file; no se ejecuta texto del archivo.
Las escrituras requieren destino relativo explícito, creación sin sobrescribir,
coincidencia única (incluidas coincidencias solapadas), comprobación de
preservación, revisión de bytes previa, propuesta con ticket y la transacción
verificada existente. Si un requisito de la propuesta exacta no se cumple, falla
sin entregar un plan alternativo de escritura. Los cambios externos previos a
aprobación invalidan la revisión.

No es una interfaz de propósito general ni evidencia de precisión cognitiva
global. Los modelos E5/SetFit siguen en diagnóstico; esta ruta no los califica
ni modifica sus cabezas. La latencia de CLI incluye inicialización, SQLite y
aprobación cuando corresponde, y no equivale a latencia en Android físico.

Pruebas:
`python3 tests/hce_nx_literal.py --bin ./target/debug/deus-ex-machina --report /tmp/dem-literal.json`
`python3 tests/hce_nx_route_holdout.py --assets /path/e5 --head models/nx-e5-head.json --report /tmp/dem-routing.json`

## Diagnóstico de enrutamiento E5 V15

La cabeza original, la nueva cabeza robusta y la puerta selectiva son
experimentos separados. El entrenamiento local de la cabeza logística usa
E5 congelado y conjuntos de calibración separados por temas; no usa los
holdouts como entrenamiento. Las nuevas probabilidades están calibradas
con Platt, sin afirmar calibración para tráfico real. El archivo
`models/nx-e5-robust-head.json` conserva `qualified:false`. No sustituir
`models/nx-e5-head.json` ni activar el modelo automáticamente.

La puerta selectiva limita la aceptación a definiciones nominales
inequívocas. Es un diagnóstico de menor cobertura, no una solución general
de clasificación. La operación literal Rust es independiente de E5 y
conserva el protocolo de revisión existente.

Reproducir (solo activos públicos locales verificados):
- `python3 scripts/nx_route_robust.py --assets /path/e5 --head /tmp/head.json --report /tmp/robust.json --holdout models/nx-route-holdout-v15.json --diagnostic /tmp/dem-routing.json`
- `python3 scripts/nx_route_selective.py --assets /path/e5 --head /tmp/head.json --prior /tmp/robust.json --report /tmp/selective.json`
- `python3 tests/hce_nx_qwen_holdout.py --bin ./target/debug/deus-ex-machina --endpoint http://127.0.0.1:8081/v1 --report /tmp/qwen.json`
