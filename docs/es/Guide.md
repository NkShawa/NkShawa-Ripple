<p align="center">
  <a href="../../Guide.md" title="English"><img alt="English" src="../buttons/en.svg" width="101" height="32"></a>
  <a href="../uk/Guide.md" title="Українська"><img alt="Українська" src="../buttons/uk.svg" width="126" height="32"></a>
  <a href="../ru/Guide.md" title="Русский"><img alt="Русский" src="../buttons/ru.svg" width="103" height="32"></a>
  <a href="../pl/Guide.md" title="Polski"><img alt="Polski" src="../buttons/pl.svg" width="86" height="32"></a>
  <a href="../de/Guide.md" title="Deutsch"><img alt="Deutsch" src="../buttons/de.svg" width="103" height="32"></a>
  <br>
  <a href="../fr/Guide.md" title="Français"><img alt="Français" src="../buttons/fr.svg" width="106" height="32"></a>
  <a href="Guide.md" title="Español"><img alt="Español" src="../buttons/es-active.svg" width="101" height="32"></a>
  <a href="../be/Guide.md" title="Беларуская"><img alt="Беларуская" src="../buttons/be.svg" width="132" height="32"></a>
  <a href="../crh/Guide.md" title="Qırımtatarca"><img alt="Qırımtatarca" src="../buttons/crh.svg" width="137" height="32"></a>
  <a href="../tt/Guide.md" title="Татарча"><img alt="Татарча" src="../buttons/tt.svg" width="111" height="32"></a>
</p>
<p align="center">
  <a href="README.md">Inicio</a> ·
  <a href="BUILD.md">Compilación</a> ·
  <a href="CHANGELOG.md">Historial de cambios</a> ·
  <a href="LANGUAGES.md">Idiomas</a>
</p>

# Guía de NkShawa Ripple

## Primeros pasos

Extrae todo el archivo y ejecuta **NkShawa-Ripple.exe**. Deja `bridge.py`, `scrobble.py` y la carpeta `runtime` junto al ejecutable. Python viene incluido.

Cierra el reproductor antes de actualizar. Extrae la nueva versión en otra carpeta. Ambas versiones comparten el perfil de Windows.

Elige el [idioma de la interfaz](LANGUAGES.md). El inglés es la opción predeterminada. Inicia sesión con Google para acceder a tu biblioteca o continúa como invitado. El anillo de la esquina superior derecha permite cambiar el idioma y repetir la visita guiada.

Prueba los códigos `uk`, `be` o `crh`. El último muestra las dos escrituras del tártaro de Crimea. Si tu biblioteca ya está conectada, no hace falta volver a iniciar sesión.

Pulsa **/** para buscar una canción. En **⋯** puedes ponerla al principio o al final de la cola. Crea una lista en el PC y añade canciones desde ese mismo menú.

<a id="radio"></a>

## Buscar música y emisoras

Pulsa **Ctrl + K**, escribe una canción, artista o emisora y pulsa **Intro**. En **Todo**, las emisoras aparecen encima de la música. Las pestañas **Música** y **Radio** filtran los resultados. **Reproducir todo** solo añade música a la cola.

Busca por nombre de emisora. Si también hay música, verás hasta dos emisoras arriba. El botón **Radio** junto a la búsqueda abre el directorio. Regula el volumen en la barra y pulsa el cuadrado para detener la emisión.

Selecciona una emisora para abrir su ficha. El logotipo aparece en la búsqueda y el directorio y, durante la emisión, en la barra inferior y el minirreproductor. Se pueden escuchar en directo las emisoras de noticias y tertulias compatibles. Las musicales tienen una ficha informativa. El botón de Radio Bayraktar abre su web.

La consulta se envía a YouTube Music y [Radio Browser][rb] al confirmarla. Los filtros cambian la vista. La búsqueda de emisoras usa los primeros 96 caracteres. Omite consultas de menos de dos caracteres, las que empiezan por `www.` o contienen `/`, `\` o `@`. Se guardan hasta 20 consultas durante dos minutos. Actualizar omite la caché.

Los logotipos se cargan por HTTPS al desplazarte. El servidor ve tu IP, pero no recibe la búsqueda ni tus credenciales de Google. La caché puede actualizarlos en la siguiente consulta tras siete días. Si faltan, se muestra el icono de radio, el código del país o FM. El directorio no requiere Google. Windows conecta con la emisora, a veces mediante HTTP sin cifrar.

<a id="account"></a>

## Inicio de sesión y Me gusta

Conecta YouTube Music en los ajustes e inicia sesión con Google. Abre los temas que te gustan en la biblioteca. El anillo alrededor de 👍 indica la carga. Pulsa 👍 en el reproductor o el menú de la canción. Vuelve a pulsar para quitar el Me gusta. El corazón guarda favoritos solo en este PC.

Si desaparece la biblioteca, espera a que se restaure la sesión y comprueba la red y la conexión en los ajustes de cuenta. Vuelve a iniciar sesión si hace falta. Desconectar Google solo elimina la sesión local. Actualiza la lista antes de repetir un Me gusta sin confirmar.

<a id="scrobbling"></a>

## Scrobbling y sesión privada

El scrobbling está desactivado de forma predeterminada. Conecta uno o ambos servicios en los ajustes.

- **ListenBrainz**. Copia tu token desde los [ajustes de ListenBrainz][lb], pégalo en el campo correspondiente y pulsa Conectar.
- **Last.fm**. [Registra una aplicación][fm]. Introduce **API key** y **Shared secret**, conecta la cuenta, autoriza el acceso en el navegador y confirma en el reproductor. No escribas tu contraseña en el reproductor.

Desde la próxima canción el servicio recibe título, artista, álbum si está disponible, duración y hora de inicio. Las canciones de más de 30 segundos cuentan al alcanzar la mitad o cuatro minutos, lo que ocurra antes. Se excluyen pausas, saltos y radio. La [regla de Last.fm][rule] también se aplica a [ListenBrainz][listen].

También se incluyen canciones locales si están activadas. Tu perfil puede ser público. Tras un fallo quedan hasta 500 registros para reintentar el envío. Desconectar elimina del PC las claves y los envíos pendientes del servicio. La sesión privada oculta el estado de Discord y pausa el scrobbling, el historial y las estadísticas de NkShawa hasta desactivarla o reiniciar. La cola y la canción actual se conservan. Los ajustes del historial de YouTube Music no cambian.

## Reproductor y estudio

Guarda la cola como lista, elimina duplicados o vacíala. Puedes deshacer la limpieza hasta el siguiente cambio. El símbolo ≥ indica que faltan duraciones. Parar al final de la canción tiene prioridad sobre la repetición y el fundido. Cambiar de pista manualmente cancela el temporizador.

La onda abre el estudio. AI DJ crea mezclas a partir de una canción, tus Me gusta o el historial. Las dos últimas opciones requieren iniciar sesión. Ordena con las flechas. Puedes recuperar la cola anterior durante la sesión. La radio de la canción permite seguir escuchando al final de la cola.

Ajusta el ecualizador y guarda `preset.json`. El fundido dura de 1 a 12 segundos si la siguiente pista está lista. Puede omitirse al repetir o en pistas breves. El preajuste de karaoke atenúa el centro de la mezcla estéreo y a veces algunos instrumentos. La pista instrumental independiente requiere un [modelo adicional](BUILD.md#demucs).

En karaoke, selecciona la canción actual, escribe la letra línea por línea y marca el inicio de cada línea o palabra al escuchar. Usa − y + para cambiar de línea. Guarda el LRC y abre la carpeta. En los ajustes puedes desactivar los efectos Fluid y vidrio y exportar los colores en `theme.json`.

## Atajos de teclado

| Teclas | Acción |
| --- | --- |
| `/` · `Ctrl + K` | Buscar |
| `Space` | Reproducir o pausar |
| `Esc` | Cerrar el panel o volver |
| `Alt + M` | Minirreproductor |
| `Alt + Enter` | Abrir la galería de la tarjeta bajo el puntero |
| `←` · `→` | Recorrer las portadas |
| `Ctrl + Alt + Space` | Reproducir o pausar |
| `Ctrl + Alt + ← / →` | Pista anterior o siguiente |
| `Ctrl + Alt + ↑ / ↓` | Volumen |
| `Ctrl + Alt + M` | Minirreproductor |

Los atajos globales funcionan si Windows puede registrarlos y están libres.

## Cuentas y privacidad

Discord Rich Presence muestra la pista actual. Puedes ocultar las canciones locales, las portadas y el estado en pausa. Para el control remoto conecta el móvil a la misma red IPv4 privada de confianza, abre la dirección indicada e introduce el código. La sesión HTTP dura hasta 30 minutos. Mantén privados la dirección y el código.

La búsqueda local está desactivada de forma predeterminada. Al activarla se examinan las carpetas de música e importación. La búsqueda de portadas envía títulos y artistas a YouTube Music. La carpeta del perfil de Windows es `%LOCALAPPDATA%\NkShawa\Native8`.

| Archivo o carpeta | Contenido |
| --- | --- |
| `listening.bin` · `google.bin` | Claves de scrobbling, envíos pendientes y sesión de Google protegidos por Windows DPAPI |
| `AuthBrowser` | Perfil del navegador para iniciar sesión |
| `state.json` · `studio-library.json` | Ajustes, cola, listas e historial |
| `catalog.sqlite3` · `Covers` · `AudioCache` | Caché de catálogo, portadas y audio |
| `Studio` · `Import` | Letras, ajustes de sonido, estadísticas, temas, exportaciones y archivos para importar |

Al comunicar un error indica las versiones de NkShawa y Windows, los pasos y el mensaje sin datos personales. No publiques perfiles, cookies, cabeceras de peticiones ni códigos de acceso.

[rb]: https://api.radio-browser.info/
[lb]: https://listenbrainz.org/settings/
[fm]: https://www.last.fm/api/account/create
[rule]: https://www.last.fm/api/scrobbling
[listen]: https://listenbrainz.readthedocs.io/en/latest/users/api/core.html
