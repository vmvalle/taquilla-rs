# Spec Delta

## ADDED Requirements

### Requirement: Catálogo compartido entre hilos
El catálogo SHALL poder compartirse entre hilos, con lecturas simultáneas y escrituras exclusivas; un lector MUST ver siempre el catálogo antes o después de cada alta, nunca a medias.

#### Scenario: Ocho lectores y un escritor
- **WHEN** ocho hilos buscan cines mientras otro publica 50 espectáculos de cine
- **THEN** ningún lector ve disminuir el número de resultados, todos terminan sin errores y el catálogo final tiene 62 espectáculos
