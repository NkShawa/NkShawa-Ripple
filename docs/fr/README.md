<p align="center"><img src="../../assets/icon.png" width="84" alt="NkShawa"></p>
<h1 align="center">NkShawa · Ripple 9.0.0</h1>
<p align="center">
  <a href="../../README.md" title="English"><img alt="English" src="../buttons/en.svg" width="101" height="32"></a>
  <a href="../uk/README.md" title="Українська"><img alt="Українська" src="../buttons/uk.svg" width="126" height="32"></a>
  <a href="../ru/README.md" title="Русский"><img alt="Русский" src="../buttons/ru.svg" width="103" height="32"></a>
  <a href="../pl/README.md" title="Polski"><img alt="Polski" src="../buttons/pl.svg" width="86" height="32"></a>
  <a href="../de/README.md" title="Deutsch"><img alt="Deutsch" src="../buttons/de.svg" width="103" height="32"></a>
  <br>
  <a href="README.md" title="Français"><img alt="Français" src="../buttons/fr-active.svg" width="106" height="32"></a>
  <a href="../es/README.md" title="Español"><img alt="Español" src="../buttons/es.svg" width="101" height="32"></a>
  <a href="../be/README.md" title="Беларуская"><img alt="Беларуская" src="../buttons/be.svg" width="132" height="32"></a>
  <a href="../crh/README.md" title="Qırımtatarca"><img alt="Qırımtatarca" src="../buttons/crh.svg" width="137" height="32"></a>
  <a href="../tt/README.md" title="Татарча"><img alt="Татарча" src="../buttons/tt.svg" width="111" height="32"></a>
</p>
<p align="center">Lecteur de musique pour Windows x64 développé avec Rust et Slint</p>
<p align="center"><a href="https://github.com/NkShawa/NkShawa-Ripple/releases/latest"><strong>Télécharger pour Windows</strong></a></p>
<p align="center">
  <a href="Guide.md">Guide</a> ·
  <a href="BUILD.md">Compilation</a> ·
  <a href="CHANGELOG.md">Historique des versions</a> ·
  <a href="LANGUAGES.md">Langues</a>
</p>

![Accueil avec lecteur, file d’attente et recommandations](../home.png)

Parcourez votre bibliothèque YouTube Music, composez une file d’attente avec AI DJ et réglez le son dans le studio. Vous pouvez aussi rechercher une station de radio par son nom. Le lecteur a sa propre fenêtre. La connexion à Google ouvre une fenêtre de navigateur distincte.

## Premiers pas

1. Téléchargez **windows-x64.zip** et `SHA256SUMS.txt` depuis la [dernière version][release]. Le programme n’est pas signé. Comparez la somme SHA-256 de l’archive à la valeur publiée.
2. Décompressez toute l’archive et lancez **NkShawa-Ripple.exe**. Gardez `bridge.py`, `scrobble.py` et le dossier `runtime` à côté de l’exécutable. Python est inclus.
3. Choisissez la [langue de l’interface](LANGUAGES.md). L’anglais est présélectionné. Connectez-vous avec Google pour accéder à votre bibliothèque ou continuez en tant qu’invité. L’anneau en haut à droite permet de changer de langue et de revoir la visite guidée.

<details>
<summary>Aperçu du choix de langue</summary>

![Recherche de langues avec drapeaux et noms locaux et anglais](../setup.png)

</details>

## Rechercher de la musique et des radios

Appuyez sur **Ctrl + K**, saisissez un titre, un artiste ou une station et appuyez sur **Entrée**. Dans **Tout**, les stations apparaissent au-dessus des titres. **Musique** et **Radio** filtrent la liste. **Tout lire** ajoute uniquement la musique à la file d’attente.

![Résultats distincts pour la radio et la musique](../search.png)

Sélectionnez une station pour ouvrir sa fiche. Son logo figure dans la recherche et l’annuaire, puis dans la barre de lecture et le mini-lecteur pendant la diffusion. L’écoute en direct est disponible pour certaines radios d’information et de débats. Les radios musicales disposent d’une fiche descriptive. Le bouton de Radio Bayraktar ouvre le site de la station.

<details>
<summary>Annuaire des stations</summary>

![Annuaire des stations](../radio.png)

</details>

## Personnaliser le lecteur

| Action | Marche à suivre |
| --- | --- |
| Aimer un titre sur YouTube Music | Cliquez sur 👍 dans le lecteur. Un second clic retire la mention. Consultez les titres aimés de la bibliothèque. |
| Enregistrer sur ce PC | Le cœur ajoute un favori dans NkShawa sans changer les mentions sur Google. |
| Enregistrer les écoutes | Connectez [Last.fm ou ListenBrainz](Guide.md#scrobbling) dans les paramètres de scrobbling. |
| Organiser la file | En mode édition, enregistrez une playlist, retirez les doublons, videz la file ou annulez le dernier nettoyage. |
| Créer un mix | Dans **Studio → AI DJ**, partez d’un titre, de vos mentions J’aime sur YouTube Music ou de votre historique. Réorganisez le mix avant de remplacer la file. |
| Régler le son | Dans le studio, choisissez un préréglage et ajustez l’égaliseur et la durée du fondu enchaîné. |
| Synchroniser les paroles | Dans **Studio → Karaoké**, marquez le début des lignes et des mots puis enregistrez le fichier LRC. |
| Apparence | L’anneau donne accès aux thèmes, au mode OLED, aux animations Fluid, au verre dépoli et aux formes des pochettes. |
| Autres appareils | Activez la télécommande sur un réseau privé de confiance. Discord Rich Presence dispose de réglages de confidentialité distincts. |

![Studio · AI DJ](../studio.png)

*Les captures montrent un profil de démonstration avec des titres et des stations fictifs et des pochettes générées.*

## Comptes et confidentialité

- NkShawa utilise la bibliothèque non officielle `ytmusicapi`. L’accès au catalogue et aux paroles peut varier. [Retrouver sa bibliothèque](Guide.md#account)
- La recherche validée est envoyée à YouTube Music et, pour les stations, à [Radio Browser][rb]. [Détails](Guide.md#radio)
- L’analyse des fichiers locaux est désactivée par défaut. Gardez confidentiel le profil enregistré dans `%LOCALAPPDATA%\NkShawa\Native8`.

## Développement

[Compiler et tester](BUILD.md) · [Relire les traductions](LANGUAGES.md) · [Installer Hybrid Demucs](BUILD.md#demucs)

| Code source | Fonction |
| --- | --- |
| [ui/app.slint](../../ui/app.slint) · [assets](../../assets) | Interface, animations et ressources Windows |
| [src/main.rs](../../src/main.rs) | Navigation, file et transitions |
| [src/audio.rs](../../src/audio.rs) · [src/effects.rs](../../src/effects.rs) | Sortie et traitement du son |
| [src/bridge.rs](../../src/bridge.rs) · [bridge.py](../../bridge.py) | Catalogue et messages JSON |
| [src/language.rs](../../src/language.rs) · [locales](../../locales) | Langues, dictionnaires et recherche |
| [src/broadcast.rs](../../src/broadcast.rs) · [tests/test_stations.py](../../tests/test_stations.py) | Stations, diffusion et vérification des adresses |
| [src/ratings.rs](../../src/ratings.rs) | Synchronisation des mentions et contrôle de session |
| [src/listening.rs](../../src/listening.rs) · [scrobble.py](../../scrobble.py) | Last.fm · ListenBrainz |
| [src/studio.rs](../../src/studio.rs) | Mix, son, karaoké, thèmes et statistiques |
| [src/discord.rs](../../src/discord.rs) · [src/remote.rs](../../src/remote.rs) | Statut Discord et télécommande réseau |
| [tests](../../tests) · [scripts](../../scripts) | Tests et création de l’archive Windows |

Versions des dépendances · [Cargo.lock](../../Cargo.lock) · [requirements.txt](../../requirements.txt)

[release]: https://github.com/NkShawa/NkShawa-Ripple/releases/latest
[rb]: https://api.radio-browser.info/
