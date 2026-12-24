<p align="center">
  <a href="../BUILD.md" title="English"><img alt="English" src="../buttons/en.svg" width="101" height="32"></a>
  <a href="../uk/BUILD.md" title="Українська"><img alt="Українська" src="../buttons/uk.svg" width="126" height="32"></a>
  <a href="../ru/BUILD.md" title="Русский"><img alt="Русский" src="../buttons/ru.svg" width="103" height="32"></a>
  <a href="../pl/BUILD.md" title="Polski"><img alt="Polski" src="../buttons/pl.svg" width="86" height="32"></a>
  <a href="../de/BUILD.md" title="Deutsch"><img alt="Deutsch" src="../buttons/de.svg" width="103" height="32"></a>
  <br>
  <a href="BUILD.md" title="Français"><img alt="Français" src="../buttons/fr-active.svg" width="106" height="32"></a>
  <a href="../es/BUILD.md" title="Español"><img alt="Español" src="../buttons/es.svg" width="101" height="32"></a>
  <a href="../be/BUILD.md" title="Беларуская"><img alt="Беларуская" src="../buttons/be.svg" width="132" height="32"></a>
  <a href="../crh/BUILD.md" title="Qırımtatarca"><img alt="Qırımtatarca" src="../buttons/crh.svg" width="137" height="32"></a>
  <a href="../tt/BUILD.md" title="Татарча"><img alt="Татарча" src="../buttons/tt.svg" width="111" height="32"></a>
</p>
<p align="center">
  <a href="README.md">Accueil</a> ·
  <a href="Guide.md">Guide</a> ·
  <a href="CHANGELOG.md">Historique des versions</a> ·
  <a href="LANGUAGES.md">Langues</a>
</p>

# Compiler NkShawa Ripple pour Windows x64

Le dépôt comprend l’interface Slint, le lecteur Rust, le module de catalogue Python, les ressources et les tests. [Télécharger la version compilée][release]

## 1. Outils

- Installez Git, PowerShell et la version stable de Rust x64 avec Cargo.
- Pour MSVC, installez Visual Studio Build Tools avec C++ et Windows SDK. Pour GNU, ajoutez MinGW-w64, GCC, `windres` et `ar` au `PATH`.
- Copiez le dossier `runtime` de la version publiée et passez l’étape 3 ou préparez CPython 3.15 x64 avec pip et le paquet embarqué correspondant pour Windows. La version publiée utilise CPython 3.15.2.

## 2. Compilation dans PowerShell

```powershell
git clone https://github.com/NkShawa/NkShawa-Ripple.git
Set-Location NkShawa-Ripple
cargo build --release --locked
```

`target\release\NkShawa.exe` · Le script compile l’interface Slint et intègre les dictionnaires, les drapeaux, l’icône et le manifeste Windows. Gardez les chemins locaux des outils hors de Git.

## 3. Environnement du catalogue

Extrayez CPython Embedded dans un dossier `runtime` vide à la racine du projet. Vérifiez le chemin `runtime\python.exe`. La commande `py -3.15` lance l’installation complète de Python avec pip.

```powershell
@('python315.zip', '.', 'packages') | Set-Content -Encoding ascii runtime\python315._pth
py -3.15 -m pip install --no-compile --no-deps --target runtime\packages -r requirements.txt
.\runtime\python.exe -I -B -X utf8 -c "import requests, mutagen, ytmusicapi, yt_dlp"
```

## 4. Tests et création du paquet

```powershell
cargo test --release --locked
.\runtime\python.exe -I -B -X utf8 -m unittest discover -s tests -v
.\runtime\python.exe -I -B -X utf8 scripts\package.py --exe target\release\NkShawa.exe --runtime runtime
Get-FileHash -Algorithm SHA256 dist\*.zip
Get-Content dist\SHA256SUMS.txt
```

Le script vérifie la structure et les dépendances, lit la version dans `Cargo.toml`, crée et vérifie le ZIP. Si `CARGO_TARGET_DIR` est défini, précisez le chemin réel avec `--exe`.

Les tests utilisent des profils temporaires pour les mentions J’aime, les changements de compte, les pannes réseau, le scrobbling, la recherche de stations et le cache. Rust vérifie aussi les [dictionnaires et drapeaux](LANGUAGES.md). Trois tests sont ignorés par défaut.

| Test | Exécution |
| --- | --- |
| `silent_local_station` | Périphérique audio Windows et silence fourni par un serveur local. `cargo test --release --locked silent_local_station -- --ignored` |
| `silent_transport` | Indiquez dans `NK_TEST_FILE` un de vos fichiers audio de plus de huit secondes. |
| `desktop_ready` | Lancez d’abord Discord Desktop. |

La fonctionnalité `lab` sert aux tests d’interface et empêche l’envoi de mentions J’aime. Désactivez-la pour la publication.

## 5. Vérification de l’archive

Comparez le SHA-256 à `SHA256SUMS.txt` et décompressez le ZIP dans un nouveau dossier. Vérifiez le contenu.

`NkShawa-Ripple.exe` · `bridge.py` · `scrobble.py` · `requirements.txt` · `Guide.md` · `docs/uk/Guide.md` · `docs/buttons/` · `licenses/flag-icons.txt` · `runtime`

Testez le lecteur, le menu des titres, le studio et les paramètres. Après redémarrage, vérifiez le compte. Excluez la musique personnelle, les profils de navigateur, les projets du studio et `%LOCALAPPDATA%\NkShawa`.

<a id="demucs"></a>

## Hybrid Demucs

Ce module facultatif extrait la partie instrumentale de vos enregistrements. Utilisez un environnement Python 3.11 ou ultérieur prenant en charge `torchaudio.models.hdemucs_high` (`av`, `numpy`, `torch`, `torchaudio`).

Définissez le chemin absolu de Python dans `NKSHAWA_STUDIO_PYTHON` ou utilisez `studio-runtime\Scripts\python.exe`. Placez `hdemucs_high_trained.pt` à côté du programme. Le ZIP exclut le modèle et ses dépendances.

[SHA-256](../../src/separate.py) · `a004b2790d73ffeaa535db458a1a79b539dfdbafBccc31f275d07e632ebd7816`

## Communication avec le catalogue

`runtime\python.exe -I -B -X utf8 bridge.py`

Rust lance le catalogue dans un processus enfant. Chaque ligne contient un objet JSON en UTF-8. `ratings` lit les identifiants, `rating` modifie une mention. Les réponses sont vérifiées par titre, requête et session. Seules les lectures sont réessayées.

[release]: https://github.com/NkShawa/NkShawa-Ripple/releases/latest
