<p align="center"><img src="../../assets/icon.png" width="84" alt="NkShawa"></p>
<h1 align="center">NkShawa · Ripple 9.0.0</h1>
<p align="center">
  <a href="../../README.md" title="English"><img alt="English" src="../buttons/en.svg" width="101" height="32"></a>
  <a href="../uk/README.md" title="Українська"><img alt="Українська" src="../buttons/uk.svg" width="126" height="32"></a>
  <a href="../ru/README.md" title="Русский"><img alt="Русский" src="../buttons/ru.svg" width="103" height="32"></a>
  <a href="../pl/README.md" title="Polski"><img alt="Polski" src="../buttons/pl.svg" width="86" height="32"></a>
  <a href="../de/README.md" title="Deutsch"><img alt="Deutsch" src="../buttons/de.svg" width="103" height="32"></a>
  <br>
  <a href="../fr/README.md" title="Français"><img alt="Français" src="../buttons/fr.svg" width="106" height="32"></a>
  <a href="README.md" title="Español"><img alt="Español" src="../buttons/es-active.svg" width="101" height="32"></a>
  <a href="../be/README.md" title="Беларуская"><img alt="Беларуская" src="../buttons/be.svg" width="132" height="32"></a>
  <a href="../crh/README.md" title="Qırımtatarca"><img alt="Qırımtatarca" src="../buttons/crh.svg" width="137" height="32"></a>
  <a href="../tt/README.md" title="Татарча"><img alt="Татарча" src="../buttons/tt.svg" width="111" height="32"></a>
</p>
<p align="center">Reproductor de música para Windows x64 desarrollado con Rust y Slint</p>
<p align="center"><a href="https://github.com/NkShawa/NkShawa-Ripple/releases/latest"><strong>Descargar para Windows</strong></a></p>
<p align="center">
  <a href="Guide.md">Guía</a> ·
  <a href="BUILD.md">Compilación</a> ·
  <a href="CHANGELOG.md">Historial de cambios</a> ·
  <a href="LANGUAGES.md">Idiomas</a>
</p>

![Inicio con el reproductor, la cola y las recomendaciones](../home.png)

Busca en tu biblioteca de YouTube Music, prepara la cola con AI DJ y ajusta el sonido en el estudio. También puedes buscar emisoras por nombre. El reproductor tiene su propia ventana. Para iniciar sesión en Google se abre una ventana del navegador.

## Primeros pasos

1. Descarga **windows-x64.zip** y `SHA256SUMS.txt` de la [última versión][release]. La aplicación no tiene firma digital. Compara la suma SHA-256 del archivo con la publicada.
2. Extrae todo el archivo y ejecuta **NkShawa-Ripple.exe**. Deja `bridge.py`, `scrobble.py` y la carpeta `runtime` junto al ejecutable. Python viene incluido.
3. Elige el [idioma de la interfaz](LANGUAGES.md). El inglés es la opción predeterminada. Inicia sesión con Google para acceder a tu biblioteca o continúa como invitado. El anillo de la esquina superior derecha permite cambiar el idioma y repetir la visita guiada.

<details>
<summary>Ver el selector de idioma</summary>

![Búsqueda de idiomas con nombres nativos, banderas y nombres en inglés](../setup.png)

</details>

## Buscar música y emisoras

Pulsa **Ctrl + K**, escribe una canción, artista o emisora y pulsa **Intro**. En **Todo**, las emisoras aparecen encima de la música. Las pestañas **Música** y **Radio** filtran los resultados. **Reproducir todo** solo añade música a la cola.

![Resultados separados de radio y música](../search.png)

Selecciona una emisora para abrir su ficha. El logotipo aparece en la búsqueda y el directorio y, durante la emisión, en la barra inferior y el minirreproductor. Se pueden escuchar en directo las emisoras de noticias y tertulias compatibles. Las musicales tienen una ficha informativa. El botón de Radio Bayraktar abre su web.

<details>
<summary>Directorio de emisoras</summary>

![Directorio de emisoras](../radio.png)

</details>

## Personaliza el reproductor

| Acción | Cómo hacerlo |
| --- | --- |
| Indicar que te gusta en YouTube Music | Pulsa 👍 en el reproductor. Vuelve a pulsar para quitarlo. Consulta los temas que te gustan en la biblioteca. |
| Guardar en el PC | El corazón añade la canción a los favoritos de NkShawa sin cambiar tus Me gusta de Google. |
| Registrar escuchas | Conecta [Last.fm o ListenBrainz](Guide.md#scrobbling) en los ajustes de scrobbling. |
| Organizar la cola | Al editarla puedes guardar una lista, quitar duplicados, vaciar la cola o deshacer la última limpieza. |
| Crear una mezcla | En **Estudio → AI DJ**, parte de una canción, tus Me gusta o tu historial. Ordena el resultado antes de sustituir la cola. |
| Ajustar el sonido | En el estudio, elige un preajuste, configura el ecualizador y la duración del fundido cruzado. |
| Sincronizar letras | En **Estudio → Karaoke**, marca el inicio de cada línea y palabra y guarda el archivo LRC. |
| Apariencia | El anillo permite elegir temas, modo OLED, animaciones Fluid, vidrio esmerilado y formas de las portadas. |
| Otros dispositivos | Activa el control desde el móvil en una red privada de confianza. Discord Rich Presence tiene sus propios ajustes de privacidad. |

![Studio · AI DJ](../studio.png)

*Las capturas muestran un perfil de demostración con canciones y emisoras ficticias y portadas generadas.*

## Cuentas y privacidad

- NkShawa usa la biblioteca no oficial `ytmusicapi`. El acceso al catálogo y a las letras puede variar. [Recuperar la biblioteca](Guide.md#account)
- La consulta enviada llega a YouTube Music y, para las emisoras, a [Radio Browser][rb]. [Detalles](Guide.md#radio)
- La búsqueda de archivos locales está desactivada de forma predeterminada. No compartas el perfil guardado en `%LOCALAPPDATA%\NkShawa\Native8`.

## Desarrollo

[Compilar y probar](BUILD.md) · [Revisar las traducciones](LANGUAGES.md) · [Configurar Hybrid Demucs](BUILD.md#demucs)

| Código fuente | Función |
| --- | --- |
| [ui/app.slint](../../ui/app.slint) · [assets](../../assets) | Interfaz, animaciones y recursos de Windows |
| [src/main.rs](../../src/main.rs) | Navegación, cola y transiciones |
| [src/audio.rs](../../src/audio.rs) · [src/effects.rs](../../src/effects.rs) | Salida y procesamiento de audio |
| [src/bridge.rs](../../src/bridge.rs) · [bridge.py](../../bridge.py) | Catálogo y mensajes JSON |
| [src/language.rs](../../src/language.rs) · [locales](../../locales) | Idiomas, diccionarios y búsqueda |
| [src/broadcast.rs](../../src/broadcast.rs) · [tests/test_stations.py](../../tests/test_stations.py) | Emisoras, transmisión y verificación de direcciones |
| [src/ratings.rs](../../src/ratings.rs) | Sincronización de Me gusta y control de sesión |
| [src/listening.rs](../../src/listening.rs) · [scrobble.py](../../scrobble.py) | Last.fm · ListenBrainz |
| [src/studio.rs](../../src/studio.rs) | Mezclas, sonido, karaoke, temas y estadísticas |
| [src/discord.rs](../../src/discord.rs) · [src/remote.rs](../../src/remote.rs) | Estado de Discord y control por red |
| [tests](../../tests) · [scripts](../../scripts) | Pruebas y creación del paquete de Windows |

Versiones de las dependencias · [Cargo.lock](../../Cargo.lock) · [requirements.txt](../../requirements.txt)

[release]: https://github.com/NkShawa/NkShawa-Ripple/releases/latest
[rb]: https://api.radio-browser.info/
