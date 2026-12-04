# Empaquetado MSIX para Microsoft Store

1. En **Microsoft Partner Center**, reserva el nombre de la aplicación y copia `Package/Identity/Name`, `Publisher` y `PublisherDisplayName` en `AppxManifest.xml` (la versión MSIX usa 4 segmentos, ej. `0.2.1.0`).
2. Prepara la carpeta `Assets/` con los PNG requeridos por Windows:
   - `StoreLogo.png` (50×50)
   - `Square44x44Logo.png` (44×44)
   - `Square150x150Logo.png` (150×150)
   - `Wide310x150Logo.png` (310×150)
3. Copia `ProspectIntelligence.exe`, `LICENSE`, `PRIVACY.md` y `AppxManifest.xml` a una carpeta de staging y ejecuta en Windows SDK:
   ```powershell
   makeappx pack /d .\msix-stage /p ProspectIntelligence.msix
   ```
4. Sube el `.msix` al Partner Center (Microsoft firma el paquete al aprobar la certificación).
5. En la ficha de la tienda:
   - Enlaza la URL pública de `PRIVACY.md` (o tu página web con el mismo texto).
   - Indica en las notas de certificación que la app usa la API pública del DENUE (INEGI) con un token gratuito que cada usuario obtiene en `inegi.org.mx`.
