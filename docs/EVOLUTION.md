# Evolution Engine — evaluación experimental

El laboratorio de DEM ya prueba cambios en copias temporales y la
instalación requiere una propuesta verificada y aprobación del usuario.
Evolution añade una comparación explícita de resultados.

- `dem -q ':evolucion'`: informe acotado a los últimos 120 registros.
- `dem -q ':evolucion base'`: guarda una referencia en la memoria del
  proyecto, sin copiar textos de peticiones ni resultados.
- `dem -q ':evolucion comparar'`: compara los registros nuevos con la base.

La comparación exige exactamente la misma petición, modo y proveedor.
Para cada coincidencia considera la observación más reciente. Distingue
fallo o resultado parcial, finalización sin evidencia explícita y
finalización con una comprobación registrada. Las métricas de tiempo,
caracteres de contexto y rondas solo se comparan cuando ambos resultados
tienen evidencia explícita. Una comprobación intermedia no certifica una
petición con revisión pendiente o resultado parcial. Las pruebas del
laboratorio se cuentan aparte. La referencia de medición anterior se conserva,
pero debe guardarse una nueva base tras el cambio de criterio; no se mezclan
puntuaciones incompatibles.

Si detecta un descenso en la calidad, el informe señala una regresión.
Sin tareas comparables, declara evidencia insuficiente. En DEM Core y
Studio intenta registrar la huella de las fuentes. No se atribuye
causalidad a una modificación por el mero cambio de la huella.

Gateway v1 ofrece GET /projects/:id/evolution, POST
/projects/:id/evolution/checkpoint y GET /projects/:id/evolution/comparison
bajo el prefijo local versionado. Los checkpoints son privados por
proyecto y requieren ausencia de trabajos y propuestas pendientes.

Estos datos son una muestra de observaciones, no una certificación de
madurez global ni un benchmark controlado. No autorizan cambios ni
instalación automática. El laboratorio, las pruebas y la aprobación
siguen siendo necesarios.
