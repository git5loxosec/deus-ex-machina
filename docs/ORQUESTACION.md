# Orquestación de planes (experimental)

DEM puede avanzar varios pasos dependientes dentro de un plan ya creado,
sin solicitar al usuario que vuelva a ejecutar manualmente cada paso.

`dem -q ':orquestar 1 4'` selecciona el plan cuyo primer paso es #1.
El segundo número es opcional; admite un máximo de ocho pasos por sesión
y usa cuatro por defecto. Se ejecutan únicamente los pasos del plan:
incluso dos planes con el mismo título conservan su independencia.

El orquestador reutiliza el motor de tareas existente. Verifica el estado
persistido después de cada ejecución y solo avanza si el paso queda hecho.
Las tareas ya completadas se omiten; si tenían un entregable verificable,
se comprueba nuevamente antes de avanzar.

La sesión se detiene ante aprobación, revisión, bloqueo, evidencia
obsoleta, dependencias incumplidas, cancelación o límite de pasos. No
aprueba propuestas, fuerza condiciones de energía ni reintenta errores.
Los resultados quedan en el historial normal. Para continuar, resuelve
el bloqueo con la función correspondiente y solicita otra sesión.

## Gateway

`POST /api/gateway/v1/projects/:id/orchestrate` recibe un cuerpo JSON con
`root` y `limit`. Usa las mismas restricciones de sesión que Gateway v1.
Devuelve un resumen con los pasos intentados, los verificados, el próximo
paso y sus identificadores persistentes. La petición espera al terminar
la sesión. Si se interrumpe la conexión, un paso ya iniciado puede
terminar; no se inicia automáticamente el siguiente.

No es un servicio de ejecución ilimitada ni un programador en segundo
plano. El control del usuario y la persistencia del plan permanecen intactos.
