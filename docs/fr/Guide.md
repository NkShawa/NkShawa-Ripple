<p align="center">
  <a href="../../Guide.md" title="English"><img alt="English" src="../buttons/en.svg" width="101" height="32"></a>
  <a href="../uk/Guide.md" title="Українська"><img alt="Українська" src="../buttons/uk.svg" width="126" height="32"></a>
  <a href="../ru/Guide.md" title="Русский"><img alt="Русский" src="../buttons/ru.svg" width="103" height="32"></a>
  <a href="../pl/Guide.md" title="Polski"><img alt="Polski" src="../buttons/pl.svg" width="86" height="32"></a>
  <a href="../de/Guide.md" title="Deutsch"><img alt="Deutsch" src="../buttons/de.svg" width="103" height="32"></a>
  <br>
  <a href="Guide.md" title="Français"><img alt="Français" src="../buttons/fr-active.svg" width="106" height="32"></a>
  <a href="../es/Guide.md" title="Español"><img alt="Español" src="../buttons/es.svg" width="101" height="32"></a>
  <a href="../be/Guide.md" title="Беларуская"><img alt="Беларуская" src="../buttons/be.svg" width="132" height="32"></a>
  <a href="../crh/Guide.md" title="Qırımtatarca"><img alt="Qırımtatarca" src="../buttons/crh.svg" width="137" height="32"></a>
  <a href="../tt/Guide.md" title="Татарча"><img alt="Татарча" src="../buttons/tt.svg" width="111" height="32"></a>
</p>
<p align="center">
  <a href="README.md">Accueil</a> ·
  <a href="BUILD.md">Compilation</a> ·
  <a href="CHANGELOG.md">Historique des versions</a> ·
  <a href="LANGUAGES.md">Langues</a>
</p>

# Guide de NkShawa Ripple

## Premiers pas

Décompressez toute l’archive et lancez **NkShawa-Ripple.exe**. Gardez `bridge.py`, `scrobble.py` et le dossier `runtime` à côté de l’exécutable. Python est inclus.

Fermez le lecteur avant la mise à jour. Extrayez la nouvelle version dans un dossier distinct. Les deux versions partagent le même profil Windows.

Choisissez la [langue de l’interface](LANGUAGES.md). L’anglais est présélectionné. Connectez-vous avec Google pour accéder à votre bibliothèque ou continuez en tant qu’invité. L’anneau en haut à droite permet de changer de langue et de revoir la visite guidée.

Essayez les codes `uk`, `be` ou `crh`. Le dernier affiche les deux écritures du tatar de Crimée. Si la bibliothèque est déjà connectée, inutile de vous reconnecter.

Appuyez sur **/** pour chercher un titre. Dans **⋯**, placez-le en tête ou en fin de file. Créez une playlist sur le PC et ajoutez-y des titres via ce même menu.

<a id="radio"></a>

## Rechercher de la musique et des radios

Appuyez sur **Ctrl + K**, saisissez un titre, un artiste ou une station et appuyez sur **Entrée**. Dans **Tout**, les stations apparaissent au-dessus des titres. **Musique** et **Radio** filtrent la liste. **Tout lire** ajoute uniquement la musique à la file d’attente.

Recherchez une station par son nom. Si des titres correspondent aussi, deux stations au maximum apparaissent en haut. **Radio** près de la recherche ouvre l’annuaire. Réglez le volume dans la barre de diffusion et utilisez le carré pour arrêter le direct.

Sélectionnez une station pour ouvrir sa fiche. Son logo figure dans la recherche et l’annuaire, puis dans la barre de lecture et le mini-lecteur pendant la diffusion. L’écoute en direct est disponible pour certaines radios d’information et de débats. Les radios musicales disposent d’une fiche descriptive. Le bouton de Radio Bayraktar ouvre le site de la station.

La requête part vers YouTube Music et [Radio Browser][rb] après validation. Les filtres modifient l’affichage. La recherche radio utilise les 96 premiers caractères. Elle ignore les saisies de moins de deux caractères, celles commençant par `www.` ou contenant `/`, `\` ou `@`. Le cache conserve 20 requêtes au maximum pendant deux minutes. Actualiser contourne le cache.

Les logos se chargent en HTTPS pendant le défilement. L’hébergeur voit votre IP, sans recevoir votre recherche ni vos identifiants Google. Après sept jours, le cache peut actualiser le logo à la prochaine requête. En son absence, une icône, un code pays ou FM s’affiche. L’annuaire ne nécessite aucun compte Google. Windows se connecte à la station, parfois en HTTP non chiffré.

<a id="account"></a>

## Connexion et mentions J’aime

Dans les réglages, connectez YouTube Music via Google. Ouvrez les titres aimés de la bibliothèque. L’anneau autour de 👍 indique le chargement. Cliquez sur 👍 dans le lecteur ou le menu du titre. Un deuxième clic retire la mention. Le cœur enregistre des favoris uniquement sur ce PC.

Si la bibliothèque disparaît, attendez la restauration de la session et vérifiez le réseau et la connexion dans les réglages du compte. Reconnectez-vous si nécessaire. Dissocier Google supprime seulement la session locale. Actualisez la liste avant de répéter une mention sans confirmation.

<a id="scrobbling"></a>

## Scrobbling et session privée

Le scrobbling est désactivé par défaut. Connectez un service ou les deux dans les paramètres.

- **ListenBrainz**. Copiez votre jeton depuis les [paramètres de ListenBrainz][lb], collez-le dans le champ prévu et cliquez sur le bouton de connexion.
- **Last.fm**. [Enregistrez une application][fm]. Entrez **API key** et **Shared secret**, connectez le compte, autorisez l’accès dans le navigateur puis confirmez dans le lecteur. N’y saisissez jamais votre mot de passe.

Dès le morceau suivant, le service reçoit titre, artiste, album si disponible, durée et heure de début. Les morceaux de plus de 30 secondes comptent après la moitié du titre ou quatre minutes, au premier seuil atteint. Les pauses, les sauts et la radio sont exclus. La [règle de Last.fm][rule] s’applique aussi à [ListenBrainz][listen].

Cela inclut les morceaux locaux si cette option est active. Le profil peut être public. Après un échec, jusqu’à 500 entrées attendent un nouvel envoi. La déconnexion supprime du PC les clés et les envois en attente du service. La session privée masque le statut Discord et suspend scrobbling, historique et statistiques NkShawa jusqu’à sa désactivation ou au redémarrage. La file et le titre courant sont conservés. Les réglages de l’historique YouTube Music restent inchangés.

## Lecteur et studio

Enregistrez la file comme playlist, retirez les doublons ou videz-la. L’annulation reste possible jusqu’à la prochaine modification. Le signe ≥ indique des durées inconnues. L’arrêt en fin de titre prime sur la répétition et le fondu. Un changement manuel de titre annule la minuterie.

L’onde ouvre le studio. AI DJ compose un mix à partir d’un titre, des mentions J’aime ou de l’historique. Les deux dernières options exigent une connexion. Utilisez les flèches pour trier. La file remplacée peut être restaurée durant la session. La radio du titre prend le relais en fin de file.

Réglez l’égaliseur et enregistrez `preset.json`. Le fondu dure 1 à 12 secondes si le titre suivant est prêt. Il peut être omis sur les titres courts ou en répétition. Le préréglage karaoké atténue le centre du mix stéréo et parfois certains instruments. Une piste instrumentale séparée nécessite un [modèle supplémentaire](BUILD.md#demucs).

Dans le karaoké, choisissez le titre en cours, saisissez les paroles ligne par ligne et marquez les débuts de lignes ou de mots pendant l’écoute. Utilisez − et + pour changer de ligne. Enregistrez le LRC et ouvrez le dossier. Vous pouvez désactiver les effets Fluid et verre dans les paramètres et exporter les couleurs dans `theme.json`.

## Raccourcis clavier

| Touches | Action |
| --- | --- |
| `/` · `Ctrl + K` | Recherche |
| `Space` | Lecture et pause |
| `Esc` | Fermer le panneau ou revenir |
| `Alt + M` | Mini-lecteur |
| `Alt + Enter` | Ouvrir la galerie de la carte sous le pointeur |
| `←` · `→` | Parcourir les pochettes |
| `Ctrl + Alt + Space` | Lecture et pause |
| `Ctrl + Alt + ← / →` | Titre précédent ou suivant |
| `Ctrl + Alt + ↑ / ↓` | Volume |
| `Ctrl + Alt + M` | Mini-lecteur |

Les raccourcis globaux fonctionnent si Windows peut les enregistrer et s’ils sont disponibles.

## Comptes et confidentialité

Discord Rich Presence affiche le titre en cours. Vous pouvez masquer les titres locaux, la pochette et le statut en pause. Pour la télécommande, connectez le téléphone au même réseau IPv4 privé de confiance, ouvrez l’adresse affichée et saisissez le code. La session HTTP dure jusqu’à 30 minutes. Gardez le code et l’adresse confidentiels.

L’analyse locale est désactivée par défaut. Elle parcourt les dossiers de musique et d’importation. La recherche de pochettes transmet les titres et artistes à YouTube Music. Le profil Windows se trouve dans `%LOCALAPPDATA%\NkShawa\Native8`.

| Fichier ou dossier | Contenu |
| --- | --- |
| `listening.bin` · `google.bin` | Clés de scrobbling, envois en attente et connexion Google protégés par Windows DPAPI |
| `AuthBrowser` | Profil de navigateur réservé à la connexion |
| `state.json` · `studio-library.json` | Réglages, file, playlists et historique |
| `catalog.sqlite3` · `Covers` · `AudioCache` | Cache du catalogue, des pochettes et du son |
| `Studio` · `Import` | Paroles, réglages audio, statistiques, thèmes, exports et fichiers à importer |

Dans un signalement, indiquez les versions de NkShawa et Windows, les étapes et le message d’erreur expurgé. Ne publiez ni profil, ni cookies, ni en-têtes de requêtes, ni codes d’accès.

[rb]: https://api.radio-browser.info/
[lb]: https://listenbrainz.org/settings/
[fm]: https://www.last.fm/api/account/create
[rule]: https://www.last.fm/api/scrobbling
[listen]: https://listenbrainz.readthedocs.io/en/latest/users/api/core.html
