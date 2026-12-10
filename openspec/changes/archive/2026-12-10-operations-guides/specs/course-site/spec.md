# Spec Delta

## ADDED Requirements

### Requirement: Guías de operación
El repositorio SHALL incluir en `docs/guia` guías que expliquen cómo poner el proyecto en marcha desde cero, arrancar cada servicio, ejecutar todas las pruebas, simular una apertura de venta con carga y monitorizar el sistema, y el README SHALL enlazarlas.

#### Scenario: Máquina sin nada instalado
- **WHEN** alguien sigue la guía de puesta en marcha en una máquina sin Rust, `protoc` ni Docker
- **THEN** encuentra qué instalar, en qué orden lanzar cada comando, la salida esperada y los errores habituales con su arreglo

#### Scenario: Comandos comprobados
- **WHEN** se añade o cambia un comando en una guía
- **THEN** se ejecuta contra el repositorio antes de publicarlo y la salida que se muestra es la real

#### Scenario: Guías en la web
- **WHEN** se ejecuta `course-site build`
- **THEN** cada fichero de `docs/guia` se publica como `guia-*.html` bajo el grupo «Guías de operación» del menú, y los enlaces entre capítulos y guías apuntan a páginas de la web
