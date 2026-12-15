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
5. **Asistente con IA (opcional, Gemini):** busca el Facebook, la ficha de Maps, el WhatsApp o el sitio de negocios sin contacto (siempre con la URL de origen y «sin verificar» hasta que confirmas), resume qué hace cada negocio con dos preguntas para abrir y mejora el borrador con el guion de su nicho. Requiere tu clave de Google AI Studio; con límite diario y caché local.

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
- La app solo consulta INEGI, los sitios web de los negocios y, si configuras tu clave, Gemini (sólo datos públicos del negocio salvo que actives el envío de notas; ver [PRIVACY.md](PRIVACY.md)). Nunca envía mensajes: abre WhatsApp o tu correo y tú envías.

## Plataformas

- **macOS (Apple Silicon) y iOS:** aplicación nativa en escritorio (`Prospect Intelligence.app` / instalador `.dmg`) y punto de entrada móvil en desarrollo; los releases de macOS se publican en [Releases](https://github.com/AsperSTS/rust-prospect-intelligence-engine/releases).
- **Windows (x64):** compilado, probado en CI y publicado como ejecutable directo en [Releases](https://github.com/AsperSTS/rust-prospect-intelligence-engine/releases) (aún pendiente de validación manual en hardware Windows real; requiere Microsoft Edge WebView2 Runtime, incluido en Windows 11).

## Tokens y respaldo

| Token | Obligatorio | Uso | Registro oficial |
|---|---|---|---|
| `DENUE_TOKEN` | Sí | Padrón de negocios INEGI | [API DENUE](https://www.inegi.org.mx/servicios/api_denue.html) |
| `INEGI_TOKEN` | Opcional (modo avanzado) | Indicadores económicos | [API Indicadores](https://www.inegi.org.mx/servicios/api_indicadores.html) |
| `BANXICO_TOKEN` | Opcional (modo avanzado) | Tipo de cambio USD/MXN | [API Banxico SIE](https://www.banxico.org.mx/SieAPIRest/service/v1/token) |
| `GEMINI_API_KEY` | Opcional | Búsqueda de contacto, resumen y redacción con IA | [Google AI Studio](https://aistudio.google.com/apikey) |

Datos y respaldos: `~/Library/Application Support/Prospect Intelligence/`.

**Respaldo portátil:** en Ajustes → Tokens y fuentes, «Crear respaldo» guarda un `.zip` con base, plantillas, ajustes y tokens (guárdalo en privado). En una instalación nueva, la primera pantalla permite «Cargar respaldo».

## Modelo de Inteligencia Comercial y Cálculos

Todos los puntajes e indicadores se calculan **100% en local** sobre los registros oficiales del INEGI (API del DENUE) y tu calibración ICP, sin cajas negras ni cifras inventadas.

### 1. Índice de Afinidad ICP (MCDA · 0 a 100 puntos)

Se utiliza un **Análisis de Decisión Multicriterio (MCDA — suma ponderada normalizada)** en `crates/core/src/rules.rs` (`offer_fit`) cuyos pesos suman exactamente **100 puntos**:

```mermaid
flowchart LR
    DENUE["Registro DENUE + Calibración ICP"] --> G["Giro SCIAN (22)"]
    DENUE --> E["Escala / Personal (16)"]
    DENUE --> W["Presencia digital (16)"]
    DENUE --> C["Canal directo (14)"]
    DENUE --> M["Madurez empresarial (12)"]
    DENUE --> P["Proximidad gravitacional (12)"]
    DENUE --> S["Estructura corporativa (8)"]
    G & E & W & C & M & P & S --> SUM["Índice de Afinidad (0–100)"]
    SUM -->|"≥ 70"| HIGH["Verde · Prioritario"]
    SUM -->|"40–69"| MED["Ámbar · Viable"]
    SUM -->|"< 40"| LOW["Gris · Baja afinidad"]
```

| Dimensión | Peso máximo | Criterio matemático |
| :--- | :---: | :--- |
| **Giro SCIAN** | **22** | Rama/clase exacta `22`; mismo sector 2 dígitos `10`; fuera de segmento `0` (tope global de `45` pts si el giro no pertenece al segmento elegido). |
| **Escala / personal** | **16** | Estrato seleccionado `16`; estrato adyacente (`±1`) `8`; resto `0`. |
| **Presencia digital** | **16** | Calibrable en ICP: `Sin sitio web` (prioriza brecha digital), `Con sitio web` (prioriza HTTPS/HTTP activo) o `Indistinto` (evalúa señales del sector). |
| **Disponibilidad de canal** | **14** | Calibrable en ICP: `Teléfono/WhatsApp`, `Correo`, `Visita presencial` (coordenadas + dirección) o `Cualquier canal` (`14` ambos, `9` uno, `0` ninguno). |
| **Madurez empresarial** | **12** | Calcula meses desde `fecha_alta`: `Recientes` (`≤24m → 12`), `Consolidadas` (`≥60m → 12`) o `Indistinto`. |
| **Proximidad territorial** | **12** | Si hay ubicación base, usa decaimiento gravitacional continuo; sin ubicación base, coincidencia de municipio prioritario (`12` sí, `6` general, `0` fuera). |
| **Estructura corporativa** | **8** | Agrupación automática multi-sucursal (`possible_chain_count`): `Cadenas` (`3+ → 8`), `Independientes` (`1 → 8`) o `Indistinto`. |
| **Total** | **100** | Suma exacta, acotada en `[0, 100]` y desglosada elemento por elemento en la ficha del establecimiento. |

### 2. Decaimiento Espacial Gravitacional (Reilly / Huff)

Cuando marcas tu ubicación base, la cercanía no se corta de golpe: se pondera mediante decaimiento inverso al cuadrado sobre la distancia geodésica **Haversine** ($d$, en km) respecto a tu radio de referencia $D_0 \in [1, 500]\text{ km}$:

$$s_{\text{geo}}(d) = \frac{1}{1 + \left(\frac{d}{D_0}\right)^2}, \qquad \text{Puntos} = \operatorname{round}\!\bigl(12 \cdot s_{\text{geo}}(d)\bigr)$$

| Distancia $d$ | Factor $s_{\text{geo}}(d)$ | Puntos (de 12) |
| :---: | :---: | :---: |
| $0\text{ km}$ | `1.00` (100%) | **12** |
| $D_0$ (ej. 10 km) | `0.50` (50%) | **6** |
| $2 \cdot D_0$ (ej. 20 km) | `0.20` (20%) | **2** |

### 3. Radar Territorial y Cociente de Localización (LQ)

En la pestaña **Mapa → Radar territorial** (`crates/core/src/intelligence.rs`) se calculan indicadores clásicos de economía regional sobre tu base local:

- **Cociente de Localización (Isard / Hoover):** mide si un municipio concentra más establecimientos prioritarios ($\text{Fit} \ge 70$) que el promedio de tu región:
  $$LQ_m = \frac{p_m / N_m}{P / N}$$
  - $LQ \ge 1.20$: **Clúster prioritario** (concentración superior al promedio).
  - $0.80 \le LQ < 1.20$: **Concentración media**.
  - $LQ < 0.80$: **Baja concentración**.
- **Brecha digital:** porcentaje de establecimientos sin sitio web declarado.
- **Contactabilidad directa:** porcentaje con teléfono, WhatsApp o correo disponible.

## Privacidad y fuentes

- **100% local y sin telemetría:** consulta [PRIVACY.md](PRIVACY.md). El autor no recibe, almacena ni tiene acceso a tus tokens, búsquedas ni notas.
- **Fuente oficial:** INEGI, API del DENUE (https://www.inegi.org.mx/servicios/api_denue.html), bajo los Términos de Libre Uso de la Información del INEGI. Los puntajes, filtros y análisis son propios de esta aplicación y no cuentan con aval del INEGI.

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
