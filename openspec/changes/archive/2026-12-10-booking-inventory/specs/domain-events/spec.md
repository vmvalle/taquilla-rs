# Spec Delta

## ADDED Requirements

### Requirement: Estado en el evento de publicación
`ShowPublished` SHALL llevar, por cada sesión, su id, el tipo de espectáculo, el aforo y el precio base, para que los consumidores no tengan que leer el catálogo. Un `ShowPublished` sin sesiones MUST seguir leyéndose.

#### Scenario: Evento antiguo
- **WHEN** se lee un `ShowPublished` con solo `show_id`
- **THEN** se obtiene con la lista de sesiones vacía
