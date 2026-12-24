<p align="center">
  <a href="../BUILD.md" title="English"><img alt="English" src="../buttons/en.svg" width="101" height="32"></a>
  <a href="../uk/BUILD.md" title="Українська"><img alt="Українська" src="../buttons/uk.svg" width="126" height="32"></a>
  <a href="../ru/BUILD.md" title="Русский"><img alt="Русский" src="../buttons/ru.svg" width="103" height="32"></a>
  <a href="../pl/BUILD.md" title="Polski"><img alt="Polski" src="../buttons/pl.svg" width="86" height="32"></a>
  <a href="../de/BUILD.md" title="Deutsch"><img alt="Deutsch" src="../buttons/de.svg" width="103" height="32"></a>
  <br>
  <a href="../fr/BUILD.md" title="Français"><img alt="Français" src="../buttons/fr.svg" width="106" height="32"></a>
  <a href="BUILD.md" title="Español"><img alt="Español" src="../buttons/es-active.svg" width="101" height="32"></a>
  <a href="../be/BUILD.md" title="Беларуская"><img alt="Беларуская" src="../buttons/be.svg" width="132" height="32"></a>
  <a href="../crh/BUILD.md" title="Qırımtatarca"><img alt="Qırımtatarca" src="../buttons/crh.svg" width="137" height="32"></a>
  <a href="../tt/BUILD.md" title="Татарча"><img alt="Татарча" src="../buttons/tt.svg" width="111" height="32"></a>
</p>
<p align="center">
  <a href="README.md">Inicio</a> ·
  <a href="Guide.md">Guía</a> ·
  <a href="CHANGELOG.md">Historial de cambios</a> ·
  <a href="LANGUAGES.md">Idiomas</a>
</p>

# Compilar NkShawa Ripple para Windows x64

El repositorio incluye la interfaz Slint, el reproductor Rust, el módulo de catálogo Python, recursos y pruebas. [Descargar la versión compilada][release]

## 1. Herramientas

- Instala Git, PowerShell y la versión estable de Rust x64 con Cargo.
- Para MSVC necesitas Visual Studio Build Tools con C++ y Windows SDK. Para GNU añade MinGW-w64, GCC, `windres` y `ar` a `PATH`.
- Copia la carpeta `runtime` de la versión publicada y omite el paso 3 o prepara CPython 3.15 x64 con pip y el paquete integrado correspondiente para Windows. La versión publicada usa CPython 3.15.2.

## 2. Compilación en PowerShell

```powershell
git clone https://github.com/NkShawa/NkShawa-Ripple.git
Set-Location NkShawa-Ripple
cargo build --release --locked
```

`target\release\NkShawa.exe` · El script compila la interfaz Slint e integra diccionarios, banderas, icono y manifiesto de Windows. Mantén las rutas locales de las herramientas fuera de Git.

## 3. Entorno del catálogo

Extrae CPython Embedded en una carpeta `runtime` vacía en la raíz del proyecto. Comprueba la ruta `runtime\python.exe`. El comando `py -3.15` ejecuta la instalación completa de Python con pip.

```powershell
@('python315.zip', '.', 'packages') | Set-Content -Encoding ascii runtime\python315._pth
py -3.15 -m pip install --no-compile --no-deps --target runtime\packages -r requirements.txt
.\runtime\python.exe -I -B -X utf8 -c "import requests, mutagen, ytmusicapi, yt_dlp"
```

## 4. Pruebas y empaquetado

```powershell
cargo test --release --locked
.\runtime\python.exe -I -B -X utf8 -m unittest discover -s tests -v
.\runtime\python.exe -I -B -X utf8 scripts\package.py --exe target\release\NkShawa.exe --runtime runtime
Get-FileHash -Algorithm SHA256 dist\*.zip
Get-Content dist\SHA256SUMS.txt
```

El script comprueba la estructura y las dependencias, lee la versión de `Cargo.toml`, crea y verifica el ZIP. Si configuraste `CARGO_TARGET_DIR`, indica la ruta real con `--exe`.

Las pruebas usan perfiles temporales para comprobar Me gusta, cambios de cuenta, fallos de red, scrobbling, búsqueda de emisoras y caché. Rust también verifica [diccionarios y banderas](LANGUAGES.md). Tres pruebas se omiten de forma predeterminada.

| Prueba | Ejecución |
| --- | --- |
| `silent_local_station` | Dispositivo de audio de Windows y silencio servido en local. `cargo test --release --locked silent_local_station -- --ignored` |
| `silent_transport` | Asigna a `NK_TEST_FILE` un archivo de audio propio de más de ocho segundos. |
| `desktop_ready` | Inicia primero Discord Desktop. |

La función `lab` sirve para probar la interfaz y bloquea los Me gusta reales. Desactívala en la versión pública.

## 5. Verificar el archivo

Compara el SHA-256 con `SHA256SUMS.txt` y extrae el ZIP en una carpeta nueva. Verifica su contenido.

`NkShawa-Ripple.exe` · `bridge.py` · `scrobble.py` · `requirements.txt` · `Guide.md` · `docs/uk/Guide.md` · `docs/buttons/` · `licenses/flag-icons.txt` · `runtime`

Comprueba el reproductor, el menú de canciones, el estudio y los ajustes. Tras reiniciar, verifica la cuenta. Excluye la música personal, los perfiles del navegador, los proyectos del estudio y `%LOCALAPPDATA%\NkShawa`.

<a id="demucs"></a>

## Hybrid Demucs

Este módulo opcional extrae la parte instrumental de tus grabaciones. Usa un entorno independiente de Python 3.11 o posterior compatible con `torchaudio.models.hdemucs_high` (`av`, `numpy`, `torch`, `torchaudio`).

Indica la ruta completa de Python en `NKSHAWA_STUDIO_PYTHON` o usa `studio-runtime\Scripts\python.exe`. Coloca `hdemucs_high_trained.pt` junto al programa. El ZIP excluye el modelo y sus dependencias.

[SHA-256](../../src/separate.py) · `a004b2790d73ffeaa535db458a1a79b539dfdbafBccc31f275d07e632ebd7816`

## Comunicación con el catálogo

`runtime\python.exe -I -B -X utf8 bridge.py`

Rust inicia el catálogo en un proceso hijo. Cada línea contiene un objeto JSON en UTF-8. `ratings` lee identificadores, `rating` cambia un Me gusta. Las respuestas se verifican por pista, petición y sesión. Solo se reintentan las lecturas.

[release]: https://github.com/NkShawa/NkShawa-Ripple/releases/latest
