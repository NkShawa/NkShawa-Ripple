<p align="center">
  <a href="../../CHANGELOG.md" title="English"><img alt="English" src="../buttons/en.svg" width="101" height="32"></a>
  <a href="../uk/CHANGELOG.md" title="Українська"><img alt="Українська" src="../buttons/uk.svg" width="126" height="32"></a>
  <a href="../ru/CHANGELOG.md" title="Русский"><img alt="Русский" src="../buttons/ru.svg" width="103" height="32"></a>
  <a href="../pl/CHANGELOG.md" title="Polski"><img alt="Polski" src="../buttons/pl.svg" width="86" height="32"></a>
  <a href="../de/CHANGELOG.md" title="Deutsch"><img alt="Deutsch" src="../buttons/de.svg" width="103" height="32"></a>
  <br>
  <a href="../fr/CHANGELOG.md" title="Français"><img alt="Français" src="../buttons/fr.svg" width="106" height="32"></a>
  <a href="CHANGELOG.md" title="Español"><img alt="Español" src="../buttons/es-active.svg" width="101" height="32"></a>
  <a href="../be/CHANGELOG.md" title="Беларуская"><img alt="Беларуская" src="../buttons/be.svg" width="132" height="32"></a>
  <a href="../crh/CHANGELOG.md" title="Qırımtatarca"><img alt="Qırımtatarca" src="../buttons/crh.svg" width="137" height="32"></a>
  <a href="../tt/CHANGELOG.md" title="Татарча"><img alt="Татарча" src="../buttons/tt.svg" width="111" height="32"></a>
</p>
<p align="center">
  <a href="README.md">Inicio</a> ·
  <a href="Guide.md">Guía</a> ·
  <a href="BUILD.md">Compilación</a> ·
  <a href="LANGUAGES.md">Idiomas</a>
</p>

# Historial de cambios

## [9.0.0 · Ripple](https://github.com/NkShawa/NkShawa-Ripple/releases/tag/v9.0.0)

Las versiones intermedias tras la 8.1.4 se reservaron para pruebas. La 9.0.0 reúne mejoras en el reproductor, las letras sincronizadas y la biblioteca.

[English](../../CHANGELOG.md) · [Українська](../uk/CHANGELOG.md)

## [8.1.4 · Ripple](https://github.com/NkShawa/NkShawa-Ripple/releases/tag/v8.1.4)

- Los ajustes permiten conectar [Last.fm, ListenBrainz o ambos](Guide.md#scrobbling). La sesión privada pausa el scrobbling, el estado de Discord, el historial local y las estadísticas.
- La cola muestra la duración total. Se puede guardar como lista, eliminar duplicados, vaciar la cola y deshacer la última limpieza. El temporizador permite parar al final de la canción.

## [8.1.3 · Ripple](https://github.com/NkShawa/NkShawa-Ripple/releases/tag/v8.1.3)

- Los logotipos aparecen en la búsqueda, el directorio, la barra de emisión y el minirreproductor. Si faltan, se muestra un icono de radio o el código del país. [Carga en segundo plano y caché](Guide.md#radio)
- El minirreproductor permite ajustar el volumen, detener la emisión y volver a la ventana principal.

## [8.1.2 · Ripple](https://github.com/NkShawa/NkShawa-Ripple/releases/tag/v8.1.2)

- La [búsqueda conjunta](Guide.md#radio) separa música y emisoras con filtros y recuentos. Las emisoras se buscan por nombre y se abren en el directorio sin añadirse a la cola.
- Las coincidencias exactas van primero. La aplicación guarda temporalmente las búsquedas recientes, descarta respuestas obsoletas y muestra la música aunque falle el directorio.

## [8.1.1 · Ripple](https://github.com/NkShawa/NkShawa-Ripple/releases/tag/v8.1.1)

- El país, el idioma, el códec y la tasa de bits sustituyen las etiquetas sin verificar de Radio Browser. El botón de Radio Bayraktar abre su sitio oficial sin iniciar la reproducción.

## [8.1.0 · Ripple](https://github.com/NkShawa/NkShawa-Ripple/releases/tag/v8.1.0)

- El inicio ofrece [85 opciones de idioma y escritura](LANGUAGES.md), acceso opcional con Google y una visita guiada. El inglés es la opción inicial. El bielorruso lleva la bandera blanca, roja y blanca, y ambas escrituras del tártaro de Crimea una tamga dorada sobre azul.
- Se añadieron la búsqueda con Radio Browser, las fichas de emisoras musicales y el directo para emisoras de noticias y tertulias compatibles. Las pruebas cubren traducciones, búsqueda, inicio y parada de una emisión local.

## [8.0.0 · Ripple](https://github.com/NkShawa/NkShawa-Ripple/releases/tag/v8.0.0)

Primera versión para Windows x64 en este repositorio.

- Los Me gusta de YouTube Music siguen vinculados a la canción original aunque cambies de pista. Se eliminó el límite de 250 canciones. Los favoritos locales siguen separados. Se reintenta la lectura del perfil ante errores temporales. Los ajustes permiten verificar la conexión, volver a iniciar sesión o desconectar Google.
- Interfaz Slint con temas, fondos basados en las portadas, animaciones Fluid, cola y minirreproductor. El estudio incluye AI DJ, fundido cruzado, editor LRC y estadísticas. Se añadieron Discord Rich Presence, mando por red y atajos de Windows.
- El ZIP incluye Python y la guía en ucraniano. La suma de comprobación se publica por separado. El código incluye recursos Slint, pruebas y el script de empaquetado. La ruta de Python para Hybrid Demucs se configura mediante `NKSHAWA_STUDIO_PYTHON`.
