# DEM V34 en Termux

Ensayo local de la revisión 34 del motor Rust de DEM 2.0.0 para Android ARM64. No reemplaza Studio ni modifica la instalación existente. Los clientes de Termux y los modelos se usan localmente. El informe JSON no incluye claves, texto de los proyectos ni respuestas.

## Cómo empezar

Guarda DEM34.zip en Termux mediante **Abrir con → Termux → Open directory**. Mantén DEM29.zip en Descargas o en ~/downloads. De ahí se extraen la biblioteca y los doce recursos verificados. Deja también DEM33.zip si quieres comparar con el binario de V33b. El archivo pequeño DEM33b.zip era el lanzador anterior y ya no hace falta.

Necesitas Termux ARM64 sin root, Python, unzip, Termux:API con el cliente termux-api y unos 780 MB libres para la carpeta temporal. Desconecta el cargador y, si el teléfono está caliente, deja que se enfríe antes de empezar.

```bash
cd ~/downloads && unzip -p DEM34.zip probar.sh | bash
```

Para verificar únicamente los archivos, añade `-s -- --check` después de `bash`. El lanzador extrae solo las entradas previstas en el manifiesto, coteja sus SHA-256 y ejecuta los binarios en la carpeta privada de Termux. Cada comparación usa un Studio nuevo, sin proveedores y con una carpeta temporal distinta. Al terminar se elimina el directorio temporal.

1. Si ya usas Wake Lock, pulsa Enter. Si quieres solicitarlo durante el trabajo, escribe **s** y pulsa Enter. El bloqueo puede aumentar el consumo. Si se cierra Termux de golpe, comprueba el estado del bloqueo en su notificación.
2. Mantén Termux visible durante la preparación, la comparación de CPU y la primera prueba sostenida. No hace falta que toques ningún ajuste de Android.
3. Para cada cambio pulsa Enter y espera el aviso **AHORA**. Primero pulsa Inicio y deja la pantalla encendida. Regresa a los 70 segundos. En la fase siguiente, apaga la pantalla y regresa a los 3 minutos y 30 segundos. Al final deja Termux visible. Los avisos para pulsar Enter no caducan.
4. Comparte el informe DEM-Android-V34-XXXXXXXX.json. El programa imprime la ruta al empezar y al terminar. Se guarda en /sdcard/Download cuando tiene permiso de escritura o en la carpeta personal de Termux. Ctrl+C detiene el ensayo y conserva lo ya medido.

## Qué se mide

- El lanzador Rust eco34 lee la afinidad permitida y las capacidades de CPU. Si no puede leer la capacidad, intenta identificar el grupo inferior por su frecuencia máxima de fábrica. El campo source indica el criterio. Solo reduce la máscara de la sesión de prueba antes de arrancar Studio. No cambia prioridades, frecuencias, permisos ni los núcleos del proceso de Termux.
- En la comparación se calientan primero los modelos. Después se usan nuevas parejas y traducciones en el mismo orden con el motor V33 de V33b y el motor V34. La reutilización nueva permanece desactivada. Se comparan las huellas de las respuestas y sus evidencias. Se inspeccionan la máscara nativa y las muestras de /proc. Si falta la referencia, la máscara cambia o Android no permite verificarla, no se calcula una mejora A/B. El resto del diagnóstico puede continuar.
- La prueba de repetidas activa la reutilización de V34 en otro proceso. Las fases largas de frente, fondo, pantalla apagada y recuperación usan la misma carga de V33b con la nueva caché desactivada. Así se puede ver cuánto cuesta repetir todo el cálculo. Se mantienen los vectores E5 que también reutilizaba V33. Los cambios de pantalla son manuales. La afinidad se observa periódicamente y puede cambiar entre muestras.
- engine_ms es el tiempo informado por Studio. wall_ms incluye la consulta HTTP y la espera del cliente. La mediana señala el tiempo típico. El percentil 95 permite ver las demoras largas. Las pruebas cortas y el orden de las sesiones pueden verse afectados por la temperatura, la carga del sistema y la frecuencia de la CPU.
- La lectura de batería corresponde al teléfono completo. Se descartan intervalos sin suficientes lecturas, con carga conectada, con fallos intermedios o con valores contradictorios. Se informan puntos porcentuales y la diferencia del contador de carga en las unidades que entrega el teléfono. La lectura se interrumpe si se registra una temperatura de batería de 43 °C o superior o si falla la consulta después de los reintentos. Android puede limitar o suspender una aplicación incluso con Wake Lock.

## Cambios internos

El motor conserva los modelos y los umbrales de V33. El planificador vuelve a leer la máscara antes de cada trabajo y durante inferencias largas. Dos tareas pueden avanzar en paralelo con dos núcleos. Con tres, DEM puede solapar dos direcciones y una tercera evaluación obligatoria. Cada sesión ONNX sigue usando un hilo por ejecución. Si falla la creación de un hilo, el cálculo se ejecuta en serie.

La caché de cada sesión se limita a 32 márgenes direccionales por comparador y 16 secuencias de traducción. Conserva las claves SHA-256 y los resultados intermedios en memoria del proceso. Se excluyen las traducciones con literales o marcadores protegidos. Las secuencias de tokens pueden representar texto y se consideran datos sensibles. La reutilización caduca a los 60 segundos y el motor limpia entradas al consultar o mantener la caché. No se guardan veredictos. Las reglas de nombres, cantidades y roles vuelven a ejecutarse. DEM_NX_REUSE=0 desactiva las dos cachés nuevas y DEM_NX_SERIAL=1 permite contrastar la ejecución en serie.

El traductor guarda cada palabra una vez y la consulta mediante un índice compacto. La elección de tokens evalúa ocho máximos parciales en Rust y mantiene el primer índice en caso de empate. El motor revisa los modelos fríos después de 120 segundos sin uso individual, o 24 segundos si hay poca memoria disponible. Su liberación puede aumentar el coste de la siguiente carga.

La compilación se reproduce con scripts/build34.sh, Rust 1.101.0, Android NDK r27d y ONNX Runtime 1.23.2. El archivo scripts/termux34.sh es la plantilla del lanzador. La copia probar.sh incorpora la huella del manifiesto para esta compilación.

## Resultados de laboratorio

El binario ARM64 ejecutado bajo QEMU con las bibliotecas de Android superó los 30 controles de Studio. La compilación Linux también superó los 30. No se configuraron proveedores externos y no se generaron acciones en esos controles. El ensayo físico en el teléfono queda pendiente.

Las siguientes mediciones indican medianas en milisegundos del motor Linux x86-64. Ambos motores usaron los mismos archivos de modelos y tres CPU virtuales. La primera ronda por bloques coincidió con la emulación ARM64 en otras CPU de la misma máquina. En la segunda se cerró el emulador y se alternó el orden de V33 y V34 para cada caso. En las dos se desactivó la nueva caché de V34 y se excluyó el calentamiento.

| Prueba | Consultas por versión | V33 | V34 |
| --- | ---: | ---: | ---: |
| Comparación bilingüe por bloques | 20 | 980.5 | 1062 |
| Traducción por bloques | 20 | 408 | 440 |
| Comparación bilingüe alternada | 20 | 710 | 645 |
| Traducción alternada | 20 | 314.5 | 296 |

Los textos son variantes breves de dos plantillas. Las respuestas y evidencias coincidieron en los dos motores. El tamaño de la muestra, la carga de la máquina virtual y las diferencias entre arquitecturas limitan la interpretación. Estas mediciones no acreditan la velocidad de un núcleo de bajo consumo del teléfono.

En otra sesión, con la reutilización activa y el mismo par de frases repetido 8 veces tras el calentamiento, la mediana de V34 fue de 4 ms. Ese resultado solo representa una entrada que ya se procesó. El archivo pruebas.json incluye los percentiles, las verificaciones y las huellas de los binarios.

Para repetir las mediciones de laboratorio se necesitan los ejecutables Linux compilados con nx-bilingual, la biblioteca ONNX Runtime y el directorio común de modelos. Desde la carpeta de código se pueden ejecutar las dos modalidades con estos comandos.

```bash
taskset -c 0-2 python tests/nx_measure34.py /ruta/dem33 /ruta/dem34 /ruta/models
taskset -c 0-2 python tests/nx_measure34.py --alternate /ruta/dem33 /ruta/dem34 /ruta/models
```
