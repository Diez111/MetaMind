# Plan — Calendario al nivel de Amie dentro de MetaMind

## Lo que ya existe (medido, no estimado)

| pieza | archivo | líneas |
|---|---|---|
| Núcleo de calendario | `crates/calendar-core/src/` | 1.317 |
| Vista de calendario (pestaña) | `crates/app/src/calendarview.rs` | 486 |
| Calendario lateral + filas | `crates/app/src/calendar.rs` | — |

`calendar-core` ya hace lo caro y bien: parseo `.ics` con plegado de líneas, `RRULE`, fechas
civiles sin dependencias, zona horaria local, colores estables por nombre, `expand` de ocurrencias,
`dedup`. **Eso no hay que reescribirlo.**

`calendarview` tiene cuatro modos: `Month`, `Week`, `Day`, `Agenda`. La semana es una grilla de
celdas con una columna por día y los eventos puestos por hora.

## Lo que falta para parecerse a la captura de referencia

Comprobado con grep sobre las dos vistas: **cero apariciones** de cada uno de estos.

| # | Pieza | Para qué |
|---|---|---|
| 1 | **Fila «todo el día»** | los eventos sin hora hoy caen en la grilla de horas, donde no van |
| 2 | **Marca de la hora actual** | la línea roja con la hora; sin eso no sabés dónde estás parado |
| 3 | **Vista Año** | el 4.º modo hoy es Agenda; la referencia tiene Day/Week/Month/Year |
| 4 | **Lista de calendarios con tilde** | mostrar y ocultar fuentes; hoy entran todos o ninguno |
| 5 | **Bandeja de invitaciones** | aceptar / quizás / rechazar, con la nota al lado |
| 6 | **Mini-mes navegable** | ya hay mes chico en la barra lateral; falta que se pueda clickear para saltar |
| 7 | **Buscador** | filtrar por texto en el rango visible |
| 8 | **Bloques de evento con alto por duración** | hoy son etiquetas; la referencia escala el alto y recorta con puntos suspensivos |
| 9 | **Color por calendario, no por evento** | la referencia agrupa por fuente (Work, Family, US Holidays) |
| 10 | **Solapamientos lado a lado** | dos eventos a la misma hora se reparten el ancho |

## Cómo se construye, por slices que dejan algo andando

Cada slice cierra con `cargo test -p metamind --lib` verde y `clippy` limpio.

1. **Datos primero**: `calendar-core` gana `all_day` en `Event`, `visible: bool` por calendario y
   `overlaps()` para repartir anchos. Tests con un `.ics` real del vault.
2. **Grilla**: fila de todo el día arriba, alto proporcional a la duración, reparto de solapamientos,
   línea de «ahora». Todo en `calendarview.rs`, sin tocar el núcleo.
3. **Navegación**: `Year` como quinto modo, mini-mes clickeable, flechas y «Hoy» funcionando en los
   cinco.
4. **Fuentes**: lista con tildes en la barra lateral, estado en el archivo de configuración de la
   bóveda (no en memoria), color por calendario.
5. **Invitaciones**: es lo único que necesita escribir afuera; se resuelve con el `.ics` de origen y
   el método del evento (`METHOD:REQUEST`, `PARTSTAT`). Si no hay servidor, se muestra en solo
   lectura y **se dice**.

## Lo que este plan NO va a hacer

- No inventa backend de sincronización: lee y escribe `.ics`. Si el archivo no está, la vista lo dice.
- No copia la estética de la captura: copia la **densidad de información** y las opciones. Los
  colores salen del tema de la casa.
- No mete una dependencia nueva de UI: `tiny-skia` + DOM propio, como el resto.

## Orden de ataque sugerido

Slice 1 y 2 en una sesión (son los que se ven), 3 y 4 en otra, 5 al final y solo si hay con qué
sincronizar.
