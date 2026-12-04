# Prospect Intelligence

**Español** | [English](README.en.md)

[![CI](https://github.com/AsperSTS/rust-prospect-intelligence-engine/actions/workflows/ci.yml/badge.svg)](https://github.com/AsperSTS/rust-prospect-intelligence-engine/actions/workflows/ci.yml)
[![Release macOS & Windows](https://github.com/AsperSTS/rust-prospect-intelligence-engine/actions/workflows/release.yml/badge.svg)](https://github.com/AsperSTS/rust-prospect-intelligence-engine/actions/workflows/release.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

Herramienta local para encontrar clientes en México. Sirve para cualquiera que venda algo a negocios: eliges **giro + zona + tamaño** y la app te dice **a quién contactar hoy**, te prepara el mensaje y te recuerda el seguimiento. Usa el padrón público del INEGI (DENUE).

![Lista priorizada](assets/portfolio/01-today-prioritized-list.png)

## Qué hace

1. **Elige a quién le vendes:** giro (restaurantes, dentistas, talleres, etc.), estados y tamaño del negocio.
2. **Te da una lista priorizada:** cada negocio recibe una calificación de 0 a 100 y aparece primero el que más conviene contactar hoy.
3. **Te deja el mensaje listo:** borrador para WhatsApp o correo con tu oferta. Lo revisas y lo envías tú.
4. **Te recuerda el seguimiento:** pendientes, quién respondió, notas y fechas.

Todo corre en tu computadora. No hay servidor ni suscripción, y la app no envía mensajes por ti.

## Primeros pasos

Al abrir la app por primera vez, un asistente de 6 pasos te guía. Si no quieres configurarlo ahora, pulsa **Saltar por ahora**: la app usa valores por defecto y no vuelve a mostrar el asistente.

1. **Token DENUE:** pega tu token en el campo del paso. Si aún no lo tienes, una guía animada te muestra cómo pedirlo gratis en [API DENUE](https://www.inegi.org.mx/servicios/api_denue.html). El token llega por correo. (En la primera pantalla también puedes elegir «Cargar respaldo» si ya tienes un `.zip`.)
2. **Estados donde vendes:** elige uno o más estados. La app descargará los negocios de ahí.
3. **Tamaño del negocio:** marca los rangos de personas que te sirven, de 0–5 hasta 251 o más.
4. **Giros:** elige un sector y marca los giros de la lista. Puedes sumar varios sectores, o marcar **Todo el sector**. Necesitas al menos un giro.
5. **Tu oferta:** escribe qué vendes, qué problema resuelves (opcional), tu nombre, tu WhatsApp (opcional) y el tipo de señales que te interesan.
6. **Listo:** revisa el resumen y elige cada cuánto se actualiza tu lista: **Sólo manual**, **Cada semana** o **Cada mes**. Pulsa **Descargar mis negocios**: la app descarga los estados que elegiste y abre **Negocios**.

Después del asistente:

- **Negocios → «Actualizar mi lista»:** vuelve a descargar del DENUE tus giros y estados cuando quieras.
- **Revisa sitios:** la app revisa el sitio web de cada negocio para detectar señales (sin sitio, sin HTTPS, sin WhatsApp, sin correo).
- **Hoy:** contacta a los primeros de la lista, marca el resultado y usa **Seguimientos** (Pendientes / Respondieron).
- **Exporta a Excel** la lista cuando la necesites.

Todo lo del asistente se puede cambiar en **Ajustes → Mi oferta**. Ahí los giros se eligen por sector con casillas, los municipios preferidos se eligen de los que hay en tu base, y **Tus enlaces** es una lista genérica de enlaces (reemplaza Portafolio, LinkedIn y Página web). **¿Qué problema resuelves?** reemplaza a «Diferenciador». **¿Cuántos negocios quieres ver?** ofrece Más negocios (30), Equilibrado (40) o Sólo los mejores (60).

## Cómo se calcula la calificación (Mi oferta)

| Componente | Puntos | Qué mide |
|---|---|---|
| Giro | 35 | El negocio es de uno de los giros que elegiste (mismo sector, parcial) |
| Tamaño | 25 | Su estrato coincide con el que elegiste; un estrato vecino da 12 |
| Zona | 10 | Está en un municipio preferido (sin preferencia, todos reciben 10) |
| Señales del sitio | 20 | Depende del paquete: «digital» premia que no tenga sitio, HTTPS, WhatsApp o correo |
| Negocio nuevo | 10 | Fecha de alta de 24 meses o menos (hasta 48 meses, 5) |

- Un negocio fuera de tus giros no pasa de 45.
- Los datos de contacto cuentan para la prioridad, no para la calificación.
- La calificación mínima (por defecto 40) la cambias en Ajustes → Mi oferta.
- Las reglas son auditables: cada puntaje muestra sus motivos.

## Modo avanzado

La app abre en modo simple: **Hoy, Seguimientos, Negocios y Ajustes**. En Ajustes → Modo avanzado se activan funciones para operadores: Dashboard, Métricas, Territorios, Oportunidades, Indicadores, Conversaciones, Actualizaciones, búsquedas guardadas, registrar publicación, metas diarias extra, perfiles Automatización y Web y marketing (con puntajes y métricas separados) y los tokens opcionales de INEGI y Banxico.

## Privacidad

- Datos, notas y contactos se guardan solo en tu equipo.
- Los tokens van en `credentials.env` con permisos `0600`; la base SQLite también se crea con `0600`. Ver [`credentials.env.example`](credentials.env.example).
- La app solo consulta INEGI y los sitios web de los negocios. Nunca envía mensajes: abre WhatsApp o tu correo y tú envías.

## Plataformas

- **macOS (Apple Silicon) y iOS:** aplicación nativa en escritorio (`Prospect Intelligence.app` / instalador `.dmg`) y punto de entrada móvil en desarrollo; los releases de macOS se publican en [Releases](https://github.com/AsperSTS/rust-prospect-intelligence-engine/releases).
- **Windows (x64):** compilado, probado en CI y publicado como ejecutable directo en [Releases](https://github.com/AsperSTS/rust-prospect-intelligence-engine/releases) (aún pendiente de validación manual en hardware Windows real; requiere Microsoft Edge WebView2 Runtime, incluido en Windows 11).

## Tokens y respaldo

| Token | Obligatorio | Uso | Registro oficial |
|---|---|---|---|
| `DENUE_TOKEN` | Sí | Padrón de negocios INEGI | [API DENUE](https://www.inegi.org.mx/servicios/api_denue.html) |
| `INEGI_TOKEN` | Opcional (modo avanzado) | Indicadores económicos | [API Indicadores](https://www.inegi.org.mx/servicios/api_indicadores.html) |
| `BANXICO_TOKEN` | Opcional (modo avanzado) | Tipo de cambio USD/MXN | [API Banxico SIE](https://www.banxico.org.mx/SieAPIRest/service/v1/token) |

Datos y respaldos: `~/Library/Application Support/Prospect Intelligence/`.

**Respaldo portátil:** en Ajustes → Tokens y fuentes, «Crear respaldo» guarda un `.zip` con base, plantillas, ajustes y tokens (guárdalo en privado). En una instalación nueva, la primera pantalla permite «Cargar respaldo».

## Para desarrolladores

Workspace en **Rust** + **Dioxus** + **SQLite** (`rusqlite`):

- `crates/core` — dominio, persistencia SQLite, cliente DENUE, scoring determinista y métricas.
- `crates/desktop` — lanzador de escritorio (Dioxus Desktop).
- `crates/ui` — vistas y componentes compartidos.
- `crates/cli` — utilidades por línea de comandos y respaldos.
- `crates/mobile` — punto de entrada para iOS (en desarrollo).
- `config/` — reglas configurables de giros, señales web y plantillas (`giros.json`, `senales.json`, `templates.toml`). `crates/core/src/catalog.rs` tiene los giros predefinidos (~33); sus códigos SCIAN están pendientes de verificar contra el catálogo oficial del INEGI.
- `scripts/` — empaquetadores (`bundle-macos.sh`, `bundle-windows.sh`, `bundle-ios.sh`) y guardias de higiene pública (`verify-public-hygiene.sh`).
- `legacy/` — variantes experimentales archivadas fuera del árbol activo (incluye `simple_ui`).

Nunca distribuyas builds hechos con `--embedded-tokens`: llevan el token dentro.

```sh
# Ejecutar en desarrollo
cargo run --locked -p prospect-desktop

# Pruebas, lint y auditoría de dependencias
cargo test --locked --workspace
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
cargo deny --offline --locked check
```

## Contribución, seguridad y licencia

- Cómo contribuir y checks de PR: [CONTRIBUTING.md](CONTRIBUTING.md)
- Reporte privado de vulnerabilidades: [SECURITY.md](SECURITY.md)
- Licencia [MIT](LICENSE) · Dependencias de terceros: [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)
