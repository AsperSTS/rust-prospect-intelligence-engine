# Plan: versión para usuario final

## Estado (2026-12-04)

**Hecho**
- Fase 1: S1 (`credentials.env` fuera del repo), S3 (base SQLite y -wal/-shm con 0600), `advanced_mode`, navegación de 4 pantallas (Hoy, Seguimientos, Negocios, Ajustes) y lenguaje para usuario final.
- Fase 2: perfil Mi oferta (`rules::offer_fit`) con pruebas (`crates/core/tests/offer_fit.rs`); perfiles previos sin cambios (paridad con Python).
- Fase 3 (parcial): presets de giros (`catalog.rs`), captura de códigos SCIAN y descarga DENUE por rama/clase.
- Fase 4 (parcial): sección `[mi_oferta]` en `config/templates.toml`.
- Asistente de inicio en 6 pasos (`crates/ui/src/wizard.rs`).
- Ajustes con listas (giros por sector, municipios, enlaces genéricos).

**Pendiente**
- Conteo previo con Cuantificar en la UI.
- Filtro de municipio directo en la API DENUE.
- Catálogo SCIAN completo (hoy sólo presets).
- Editor de plantillas simplificado.
- App iOS/mobile: la UI no tiene el bloque Mi oferta.
- Verificar los códigos SCIAN de los presets contra el catálogo oficial del INEGI.
- S2 y S4 son revisiones manuales (builds en `dist/`, checksums de releases).

---

Base revisada: `dev` @ `7f80f88` (v0.2.1). La copia local es idéntica a `origin/dev`.

Objetivo: cualquier persona que vende algo elige **giro + zona + tamaño**. La app le dice **a quién contactar hoy**, le prepara el mensaje y le recuerda el seguimiento.

---

## 0. Secretos y datos (primero)

| # | Hallazgo | Estado | Acción |
|---|---|---|---|
| S1 | `credentials.env` está en la raíz del repo | Ignorado por `.gitignore:25` y nunca subido a Git (sin historial) | Moverlo fuera del repo. La app ya usa `~/Library/Application Support/Prospect Intelligence/credentials.env` (permisos 0600). `AGENTS.md` dice que las credenciales viven fuera del proyecto. |
| S2 | `dist/prospectos` y `dist/Prospect Intelligence.app` (13 nov) | Ignorados | Si alguno se compiló con `--embedded-tokens`, trae tu token DENUE dentro. No compartir nada de `dist/`. Publicar sólo lo que genera CI (`release.yml` prohíbe tokens embebidos, `config.rs:118`). |
| S3 | `prospectos.db` tiene permisos `644` (otros usuarios del equipo pueden leerlo) | Contiene contactos reales | Crear la base con `0600`, igual que `credentials.env` (`write_private`). |
| S4 | Release `.dmg`/`.zip` en `release-assets/` | Ignorados | Comparar `SHA256SUMS.txt` contra el release de GitHub antes de compartirlos. |
| S5 | `scripts/_embedded_tokens.sh` | Bloquea CI correctamente | Mantener. Para la versión de usuario final no debe existir build con tokens. |

---

## 1. Calificación genérica (fit) — el cambio más importante

### Problemas actuales (`crates/core/src/rules.rs`)
1. **Sesgo industrial:** `fit()` (L314) da 15 pts a "corredor industrial" y 20 a "complejidad" según giros industriales. Un negocio de menos de 11 personas recibe 4 de 20. Un consultorio dental saca ~22/100 y queda descartado.
2. **Todo lo no industrial cae en "Otro"** (`classify()` L56, `giros.json`). `next_action()` manda a "Otro" a revisión manual (L599). Con giros abiertos, **todo** caería en revisión manual.
3. **Umbral fijo de 50** (L651): cualquier giro fuera del perfil se salta con "no conviene gastar el contacto de hoy".
4. **Perfil web con lógica invertida** (L705-750): tener sitio web suma 15 pts, cuando para quien vende webs **no tener sitio** es la oportunidad.
5. **Calificación circular** en el perfil web: "Registro revisado" suma 10 pts sólo por abrir la ficha (`refresh_fit` L503).
6. **Doble conteo de contacto:** el perfil web suma 25 por "canal disponible" en *fit* y luego `priority()` vuelve a sumar hasta 30 por contacto.
7. **Filtro de "nombre genérico" industrial** (L615): bodega, taller, ferretería, transportes…

### Nueva fórmula: perfil "Mi oferta" (`profile_id = "mi_oferta"`)
Configurada por el usuario en el arranque. Se guarda en `profile_scores` con el nuevo `profile_id`, **sin migración de esquema**.

| Componente | Pts | Regla |
|---|---|---|
| Giro | 35 | Clase SCIAN elegida = 35 · misma rama = 25 · mismo sector = 15 · otro = 0 |
| Tamaño | 25 | Estrato dentro del rango elegido = 25 · estrato vecino = 12 · resto = 0 |
| Zona | 10 | Municipio preferido = 10 (sin preferencia = 10 para todos) |
| Señales web | 20 | Paquete de señales de la oferta, 5 pts por señal, tope 20 |
| Negocio nuevo | 10 | `fecha_alta` ≤ 24 meses = 10 · ≤ 48 = 5 |
| **Total** | **100** | |

- El **contacto sale del fit** y se queda sólo en `priority()`.
- Se eliminan corredor industrial, complejidad y "registro revisado".
- `next_action()`:
  - El umbral pasa a ajuste del usuario (default **40**).
  - "Otro" sólo manda a revisión si el giro **no** fue elegido por el usuario.
  - La lista de nombres genéricos pasa al paquete de señales.
- `hypothesis_text` usa el campo "Qué problema resuelves" del perfil en vez de `giros.json`.

### Paquetes de señales (`config/senales.json` → `PAQUETES`)
El usuario elige uno al configurar su oferta:
- **Presencia digital** (quien vende webs, marketing o redes): sin sitio declarado, sitio sin HTTPS, sin botón de WhatsApp, copyright de hace 3+ años, sólo Facebook o Instagram, sin formulario.
- **Ventas y citas** (quien vende software de agenda, CRM o pagos): "agenda/cita", "reservaciones", "cotiza", "catálogo", "envíos", "pagos en línea".
- **Operación** (lo actual): sobre pedido, inventario, flotilla, ISO, producción…
- **Ninguno**: sólo giro, tamaño, zona y antigüedad.

### Criterios de aceptación
- Dentista, 0–5 personas, en un municipio preferido, con el giro 621211 elegido → fit ≥ 70.
- Un negocio de un giro no elegido nunca supera 45.
- Abrir o revisar una ficha no cambia el fit.
- Pruebas en `crates/core/tests/` para los 5 componentes, más paridad del perfil "Automatización" (no debe cambiar).

---

## 2. Giros abiertos

Hoy son sectores fijos en `crates/core/src/updates.rs:48-70`, y la consulta DENUE pone rama y clase en 0 (`sources.rs:170`).

1. **Catálogo SCIAN embebido:** `config/scian.json` con sector/subsector/rama/clase y nombres, tomado del catálogo oficial del INEGI (descargarlo y verificar códigos).
2. **Buscador con texto libre** ("dentista", "taller", "gimnasio") y selección múltiple. Presets de giros populares por verificar contra el catálogo:
   - 621211 consultorios dentales
   - 722511 restaurantes servicio completo
   - 812110 salones de belleza
   - 811111 talleres mecánicos
   - 541211 contabilidad
   - 713943 gimnasios
   - 541941 veterinarias
3. **`DenueScope` con `rama` y `clase`.** `BuscarAreaActEstr` ya acepta esos segmentos, y también **municipio**, para filtrar zona desde la API y no después.
4. **Conteo previo con `Cuantificar`** (`sources.rs:178`): "Hay 1,240 dentistas en Puebla de 0–10 personas" antes de importar. Además sirve directo para los videos.
5. Conservar los presupuestos de `updates::pull_batch` (regla de `AGENTS.md`).

---

## 3. Qué se quita (se oculta tras "Modo avanzado", apagado por defecto)

Se agrega `settings.advanced_mode: bool` (default `false`) y un interruptor al final de Ajustes. **No se borra código.**

| Se oculta | Dónde | Por qué |
|---|---|---|
| Dashboard | `ui.rs:1113,1161`, `DashboardPanel` | Repite Hoy |
| Métricas | `ui.rs:1118,1163` | Necesita cientos de contactos para decir algo |
| Territorios (mapa) | `ui.rs:1119,1164`, `maps.rs` | Basta "Abrir en Mapas ↗" en la ficha |
| Oportunidades / Cartera / Cobrado MXN-USD | `ui.rs:1120,1165,1638`, tabla `opportunities` | Es contabilidad |
| Indicadores + tokens INEGI/Banxico | `ui.rs:1121,1166,2113`, onboarding, `tokens.rs` | No ayuda a prospectar y agrega dos tokens que confunden |
| Pantalla "Actualizaciones" (lotes, recheck, "límite por clic") | `ui.rs:1132,1168` | Se cambia por el botón **"Actualizar mi lista"** |
| Selector de perfiles Automatización / Web | `scope.rs`, `ui.rs` | Se cambia por "Mi oferta" |
| "Registrar publicación" + contador | `ui.rs:1147`, `actividad.tipo='publicacion'` | Es tu hábito de contenido |
| Metas Revisados / Seguimientos | `ui.rs:1147,2012`, `settings.rs:886` | Basta una meta: contactos del día |
| Búsquedas guardadas | `analytics.rs:170` | Poco uso; vuelve en modo avanzado |
| Conversaciones como pantalla aparte | `Screen::Conversations` | Se fusiona como filtro en Seguimientos |
| App iOS | `crates/mobile`, `ui/mobile.rs`, `ios.rs` | Pausar; duplica la UI |

---

## 4. Qué se mantiene

- Importación DENUE con CRM intacto al actualizar (regla de `AGENTS.md`).
- Revisión de sitios web: correo, WhatsApp y señales (`enrich.rs`). Es lo que te diferencia.
- Prioridad del día (`priority()`) con explicación, ya sin doble conteo.
- Borrador de mensaje + botones "Abrir WhatsApp / correo / llamada". El envío sigue siendo manual.
- Seguimientos D+3 / D+7 / D+14, notas e historial.
- Exportar a Excel (`rust_xlsxwriter`).
- Respaldo `.zip` y "Cargar respaldo" al inicio.
- Tema claro/oscuro.

---

## 5. Navegación final

**Hoy · Buscar negocios · Seguimientos · Ajustes**

- **Hoy:**
  - Meta de contactos del día.
  - Lista priorizada con "por qué" en una línea.
  - Ficha con mensaje listo.
- **Buscar negocios:**
  - Giro + estado/municipio + tamaño → conteo → "Agregar a mi lista".
  - Tabla de la base con filtros.
  - Botones "Actualizar mi lista", "Revisar sitios" y "Exportar a Excel".
- **Seguimientos:** pendientes de hoy + filtro "respondieron".
- **Ajustes:**
  - Mi oferta (qué vendes, a quién, problema que resuelves, paquete de señales, umbral).
  - Mis datos (nombre, WhatsApp, sitio).
  - Mensajes.
  - Token DENUE.
  - Respaldo.
  - Apariencia.
  - Modo avanzado.

---

## 6. Primer uso (3 pasos)

1. **Token DENUE:** enlace + GIF de 30 s, validación en vivo (`check_denue`).
2. **¿Qué vendes y a quién?** Texto de oferta, giros (buscador + presets), tamaño y paquete de señales.
3. **¿Dónde?** Estado y municipios. Muestra el conteo de `Cuantificar` y descarga el primer lote dentro del presupuesto.

Quitar el estado por defecto `09` (CDMX) en `config.rs:243`; el usuario lo elige.

---

## 7. Mensajes (`config/templates.toml`, `settings/templates.rs`)

- Hoy las plantillas traen **tu** oferta fija: "Desarrollo herramientas para procesos internos", "Trabajo con software y automatización", "digitalización de procesos".
- Nuevas variables: `{oferta}` (qué vendes), `{problema}` (qué resuelves) y `{diferenciador}`, ya capturados en Ajustes → Perfil.
- Pasar de 10 variantes de WhatsApp a **4**, de correo a **2** y de seguimiento a **3**, sin bloques `[giros.*]`.
- El editor de plantillas (~2,900 líneas) se simplifica a 3 cajas (WhatsApp, correo, seguimiento) con vista previa sobre un negocio real de la base. El editor por bloques queda en modo avanzado.

---

## 8. Lenguaje visible

| Hoy | Cambia a |
|---|---|
| Estrato | Tamaño (personas) |
| Fit / Fit ≥50 | Qué tanto encaja |
| Lote / lotes incompletos | (oculto) |
| SCIAN | (oculto; sólo nombre del giro) |
| Cohorte, dimensión | (modo avanzado) |
| Enriquecer | Revisar sitios |
| Entidad | Estado |
| "Personal · datos locales" | "Tus datos se quedan en tu equipo" |

---

## 9. Orden de implementación

| Fase | Contenido | Estimado |
|---|---|---|
| 1 | S1–S3, `advanced_mode` + navegación de 4 pantallas, lenguaje | 0.5 día |
| 2 | Perfil "Mi oferta" + nueva fórmula + pruebas | 0.5–1 día |
| 3 | Catálogo SCIAN, buscador de giros, `DenueScope` con rama/clase/municipio, `Cuantificar` | 1 día |
| 4 | Plantillas genéricas, primer uso en 3 pasos | 0.5 día |
| 5 | Aceptación con copia aislada (`PROSPECTOS_HOME`) de datos DENUE reales y arranque vacío; `cargo test/clippy/fmt/deny` | 0.5 día |

Para grabar videos basta terminar las fases 1–3.

---

## 10. Reglas de `AGENTS.md` que hay que actualizar

- "Mantener separados los perfiles de oferta…": sigue cumpliéndose ("Mi oferta" es un perfil más), pero conviene aclarar que los perfiles Automatización y Web quedan en modo avanzado.
- Agregar: "La UI por defecto es la de usuario final; las funciones de operador viven tras `advanced_mode`."
