# Plan para mejora — traspaso (2026-12-04)

Objetivo: app para usuario final (cualquiera que venda algo), lista para grabar videos. Prioridad de distribución: **Windows**.

## 0. Antes de tocar nada
- Rama `dev`. **Hay cambios sin commit**, incluidos archivos sin rastrear: `crates/ui/src/wizard.rs`, `assets/denue-token.gif` y los nuevos de mapa/estilos. No usar `git clean`, `git checkout .` ni `stash` sin respaldo. Otra máquina no los ve hasta commit/push.
- Los subagentes de asistente y mapa ya cerraron; todo está incluido en el commit de este plan.
- **No hacer force push**: el historial local se reescribió y el remoto en GitHub conserva el historial viejo. Falta autorización del dueño. No hacer `pull`/merge que lo reintroduzca.

## 1. Reglas del proyecto
- Sin commits ni push sin permiso del dueño: proponer mensajes y esperar. Sin atribución a IA ni `Co-Authored-By`.
- Cargo con `--locked`. Sin `unsafe`, sin ejecución dinámica, sin desactivar TLS.
- Nunca leer, imprimir ni versionar `.env`, `credentials.env`, tokens, bases reales, contactos o exportaciones.
- Pruebas de interfaz sólo con `PROSPECTOS_HOME` aislado; no registrar contactos ficticios en la base personal.
- No editar migraciones aplicadas (`RUST_SCHEMA` 1, `updates::SCHEMA` 2); crear versión aditiva.
- Descargas sólo por acción del usuario, con presupuestos de `updates::pull_batch`.
- La app no envía mensajes; el usuario contacta a mano.
- Modo simple: funciones de operador detrás de `Settings.advanced_mode`. Perfil `mi_oferta` siempre activo en modo simple; perfiles y métricas separados, CRM compartido.
- Códigos SCIAN deben verificarse contra el catálogo oficial antes de afirmar cobertura.
- Python sólo con conda (`py314`). Tras editar código: `graphify update .`.
- La auditoría legal está diferida: no afirmar que está hecha.

## 2. Verificar y correr
```bash
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked
```
Usuario nuevo (borrar la carpeta para repetir):
```bash
PROSPECTOS_HOME="$(mktemp -d)" ./target/debug/prospect-desktop
```

## 3. Hecho
- Commit `5bc65d2`: perfil Mi oferta, modo avanzado, giros abiertos.
- Sin commit:
  - Asistente de primer uso (`wizard.rs`): token con GIF, estados, tamaño, giros, oferta, actualización. Primera sincronización sin forzar CDMX.
  - Ajustes simplificados: sectores en desplegable, selección múltiple, enlaces genéricos, umbral de encaje.
  - Core: `GovernmentClient::municipalities` (catálogo `gaia.inegi.org.mx/wscatgeo/mgem/{ent}`, sin token), `messages::offer_message_previews` y `set_offer_whatsapp`, comparación de municipios sin acentos (`catalog::fold`).
  - Desplegables y casillas con estilo (claro/oscuro); selector de municipios en Ajustes desde catálogo oficial, con carga, error y "Reintentar". Pruebas UI 31/31 y clippy UI limpios al cerrar esa tarea.
  - README, README.en y `docs/PLAN-usuario-final.md` actualizados hasta antes de esta ronda.

**Sin probar en app nativa:** carga real de municipios, "Reintentar", color de casilla marcada.

## 4. Terminado en la última ronda (falta revisión visual nativa)
- Asistente de 8 pasos: municipios desde catálogo oficial, mensajes de WhatsApp omitibles, rediseño claro/oscuro. Los municipios sólo suben prioridad; se guardan por nombre (homónimos de dos estados coinciden). Tokens de indicadores y ajustes avanzados no están en el asistente. Reglas `.wizard-*` de `style.css` parecen sin uso.
- Pestaña Mapa: mapa interactivo z5–18, marcadores agrupados y coloreados por encaje (máx. 300), ficha, "Mi ubicación", "Cerca de mí", filtros, `user_lat`/`user_lon` persistidos.
- Límites del mapa: sin pestaña en iOS; "Ver ficha" busca por nombre+municipio (con más de 60 homónimos puede abrir otro); la vista se reinicia al cambiar de pestaña; el radio sólo filtra la lista.
- **Sin probar en app nativa:** arrastre, rueda, clic, redimensionar, tamaños pequeños, GIF, carga real de municipios, temas.

Selector de ubicación para el asistente (aún no integrado):
```rust
LocationPicker { home: paths.home.clone(), lat, lon, center_hint: prospect_core::maps::MEXICO_CITY, on_pick: move |(a, o)| { /* actualizar lat/lon */ } }
// guardar: settings.set_user_location(lat.zip(lon)); settings.save(&paths)
```
Componente en `crate::mapview::LocationPicker`.

## 5. Pendiente, en orden
1. **Conteo antes de descargar** ("Hay 1,240 dentistas en Puebla"). Usar `GovernmentClient::quantify(token, entity, sector, stratum, control)`; confirmar que acepta códigos de rama/clase. Mostrar en asistente y Ajustes, con error claro. Sin cifras inventadas.
2. **Ubicación en el asistente** con `LocationPicker`; omitible y editable en Ajustes.
3. **Pantalla de descarga**: barra de progreso real, mensajes decorativos rotativos, cancelar. En toda descarga (negocios, municipios, mapa). Ver `JobLoadingOverlay` en `ui.rs`.
4. **Toda la configuración posible desde el flujo inicial**, sin terminal ni archivos.
5. Prueba completa como usuario nuevo y con copia aislada de datos reales de DENUE (verificar conteos por estado).
6. Actualizar README/README.en/docs y `graphify update .`.

## 6. Distribución: firmar Windows sin cuenta de pago
Releases por GitHub Actions (`release.yml`).
1. **SignPath Foundation** (recomendado): gratis para código abierto. Requiere solicitud del dueño, licencia OSI, repo público, build automatizado, MFA, página de política de firma. El editor mostrado es SignPath Foundation. https://signpath.org/terms
2. **Microsoft Store (MSIX)**: registro individual gratuito, firma incluida, sin avisos SmartScreen; requiere empaquetar MSIX. https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options
3. Certificado OV: ~150–300 USD/año. Azure Artifact Signing: no disponible para individuos en México.

Tareas: página de política de firma, paso de firma en `release.yml`, nota SmartScreen en README mientras no haya firma. Verificar requisitos vigentes antes de implementar.

## 7. Backlog
- Prioridad baja: ruta del día; "volver el jueves" y registro de visitas.
- En espera: mapa de oportunidades (agrega complejidad).
- Validar códigos de `PRESETS` en `crates/core/src/catalog.rs` contra SCIAN oficial (escritos de memoria).
- `cargo deny`: 4 avisos previos (`cookie`, `url`, `zip`; `chrono` sin mantenimiento). Actualizar aparte.
- Teselas de OpenStreetMap: los servidores públicos tienen política de uso; con distribución amplia puede hacer falta otro proveedor. Mantener caché, atribución y sin descarga masiva.
- Autorización pendiente: push y force push.

## 8. Mapa del código
| Área | Ruta |
|---|---|
| Configuración | `crates/core/src/config.rs` |
| Puntaje y siguiente acción | `crates/core/src/rules.rs` |
| Catálogo SCIAN | `crates/core/src/catalog.rs` |
| Fuentes INEGI | `crates/core/src/sources.rs` |
| Descargas y presupuestos | `crates/core/src/updates.rs` |
| Plantillas | `config/templates.toml`, `crates/core/src/messages.rs` |
| Mapas | `crates/core/src/maps.rs`, `crates/ui/src/mapview.rs`, `crates/ui/src/ui/mapview.rs` |
| Asistente | `crates/ui/src/wizard.rs` |
| Interfaz principal | `crates/ui/src/ui.rs` |
| Ajustes | `crates/ui/src/ui/settings.rs`, `settings/scope.rs` |
| GIF del token | `assets/denue-token.gif` |
