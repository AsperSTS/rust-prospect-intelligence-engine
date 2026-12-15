# Política de Privacidad — Prospect Intelligence

**Última actualización:** 2026-12-14

Prospect Intelligence es una aplicación de escritorio de código abierto diseñada bajo un modelo **local-first** (todo se procesa y almacena exclusivamente en tu equipo).

## 1. Datos que NO recopilamos
- No operamos servidores propios ni bases de datos en la nube.
- No recopilamos telemetría, analíticas de uso, identificadores de dispositivo ni métricas de comportamiento.
- No tenemos acceso a tus tokens, búsquedas, notas CRM, contactos ni exportaciones.

## 2. Almacenamiento local en tu equipo
Toda tu información (configuración, tokens de API, directorio descargado, notas de seguimiento e historial de caché de mapas) se guarda únicamente en tu carpeta local de datos (`PROSPECTOS_HOME` o el directorio estándar de datos de usuario de tu sistema operativo). Puedes eliminarla en cualquier momento borrando esa carpeta.

## 3. Conexiones de red y APIs de terceros
La aplicación realiza peticiones de red directas desde tu equipo hacia servicios externos únicamente cuando tú inicias una consulta o abres el mapa:
- **INEGI (API del DENUE e Indicadores):** Se envía el token gratuito proporcionado por el propio usuario para consultar información pública de establecimientos e indicadores económicos. Consulta los términos del INEGI en https://www.inegi.org.mx/servicios/api_denue.html.
- **Banxico (SIE):** Opcional; si el usuario configura su token, se consultan series públicas económicas.
- **Mapas (OpenStreetMap / proveedor configurado):** Se descargan teselas de mapa para mostrar ubicaciones; el proveedor recibe la dirección IP estándar de la petición HTTP.
- **Google Gemini (opcional, Google AI Studio):** Sólo si configuras tu propia clave `GEMINI_API_KEY` y pulsas una acción de IA (buscar contacto, resumir, mejorar borrador). Se envían a Google los datos **públicos** del negocio (nombre, giro, dirección y municipio del DENUE, y texto público de su sitio). Tus notas del CRM y las respuestas escritas por personas **sólo** se envían si activas el interruptor «Enviar a Gemini mis notas del CRM y respuestas de prospectos» en Ajustes → Mi oferta (apagado por defecto). La búsqueda de contacto usa la herramienta de búsqueda de Google. Importante: en el **plan gratuito** de Google AI Studio, Google puede usar el contenido que envías para mejorar sus productos; en el plan de pago no. Si activas el interruptor de datos privados, usa una clave del plan de pago. Términos: https://ai.google.dev/gemini-api/terms. Las respuestas se guardan en caché local y los contactos encontrados quedan «sin verificar» hasta que tú los confirmas.
- **Google Maps (enlace externo):** Al pulsar "Cómo llegar" o abrir ubicación externa, se abre tu navegador hacia Google Maps con las coordenadas del establecimiento seleccionado.

## 4. Fuente de datos y descargo de responsabilidad
- **Fuente:** INEGI, API del DENUE (Directorio Estadístico Nacional de Unidades Económicas), bajo los Términos de Libre Uso de la Información del INEGI.
- **Análisis propios:** Todos los puntajes de encaje, filtros, clasificaciones, plantillas de mensajes y análisis comerciales mostrados en la aplicación son generados localmente por Prospect Intelligence y **no cuentan con aval ni patrocinio del INEGI**.

## 5. Contacto y código fuente
El código fuente es público y auditable en:
https://github.com/AsperSTS/rust-prospect-intelligence-engine
