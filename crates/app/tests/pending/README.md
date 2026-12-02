# Specs pendientes de la reconstrucción

Estos tests describen APIs del 0.7.22 que el árbol reconstruido todavía no tiene:

- hover.rs — App::hover_path / App::press_path
- boards_undo.rs — App::board_undo, KanbanView::can_undo
- search_landing.rs — App::step_search, SearchHit::snippets[].at

Se mueven acá para que la suite compile y siga midiendo lo que sí está. Cuando cada API
vuelva al árbol, el archivo se mueve de nuevo a tests/ y el test tiene que pasar.
