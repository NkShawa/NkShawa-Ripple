<p align="center">
  <a href="../../CHANGELOG.md" title="English"><img alt="English" src="../buttons/en.svg" width="101" height="32"></a>
  <a href="../uk/CHANGELOG.md" title="Українська"><img alt="Українська" src="../buttons/uk.svg" width="126" height="32"></a>
  <a href="../ru/CHANGELOG.md" title="Русский"><img alt="Русский" src="../buttons/ru.svg" width="103" height="32"></a>
  <a href="../pl/CHANGELOG.md" title="Polski"><img alt="Polski" src="../buttons/pl.svg" width="86" height="32"></a>
  <a href="../de/CHANGELOG.md" title="Deutsch"><img alt="Deutsch" src="../buttons/de.svg" width="103" height="32"></a>
  <br>
  <a href="CHANGELOG.md" title="Français"><img alt="Français" src="../buttons/fr-active.svg" width="106" height="32"></a>
  <a href="../es/CHANGELOG.md" title="Español"><img alt="Español" src="../buttons/es.svg" width="101" height="32"></a>
  <a href="../be/CHANGELOG.md" title="Беларуская"><img alt="Беларуская" src="../buttons/be.svg" width="132" height="32"></a>
  <a href="../crh/CHANGELOG.md" title="Qırımtatarca"><img alt="Qırımtatarca" src="../buttons/crh.svg" width="137" height="32"></a>
  <a href="../tt/CHANGELOG.md" title="Татарча"><img alt="Татарча" src="../buttons/tt.svg" width="111" height="32"></a>
</p>
<p align="center">
  <a href="README.md">Accueil</a> ·
  <a href="Guide.md">Guide</a> ·
  <a href="BUILD.md">Compilation</a> ·
  <a href="LANGUAGES.md">Langues</a>
</p>

# Historique des versions

## [9.0.0 · Ripple](https://github.com/NkShawa/NkShawa-Ripple/releases/tag/v9.0.0)

Les versions intermédiaires après la 8.1.4 étaient réservées aux tests. La version 9.0.0 réunit les nouveautés du lecteur, des paroles synchronisées et de la bibliothèque.

[English](../../CHANGELOG.md) · [Українська](../uk/CHANGELOG.md)

## [8.1.4 · Ripple](https://github.com/NkShawa/NkShawa-Ripple/releases/tag/v8.1.4)

- Les réglages permettent de connecter [Last.fm, ListenBrainz ou les deux](Guide.md#scrobbling). Une session privée suspend le scrobbling, le statut Discord, l’historique local et les statistiques.
- La file affiche sa durée totale. On peut l’enregistrer comme playlist, supprimer les doublons, vider la file et annuler le dernier nettoyage. La minuterie peut arrêter la lecture à la fin du titre.

## [8.1.3 · Ripple](https://github.com/NkShawa/NkShawa-Ripple/releases/tag/v8.1.3)

- Les logos apparaissent dans la recherche, l’annuaire, la barre de diffusion et le mini-lecteur. En leur absence, une icône radio ou le code du pays reste visible. [Chargement en arrière-plan et cache](Guide.md#radio)
- Le mini-lecteur permet de régler le volume, d’arrêter la diffusion et de revenir à la fenêtre principale.

## [8.1.2 · Ripple](https://github.com/NkShawa/NkShawa-Ripple/releases/tag/v8.1.2)

- La [recherche commune](Guide.md#radio) sépare musique et stations avec filtres et compteurs. Les stations se trouvent par leur nom et s’ouvrent dans l’annuaire sans rejoindre la file.
- Les correspondances exactes arrivent en tête. L’application garde les recherches récentes en cache, ignore les réponses périmées et affiche la musique même si l’annuaire est indisponible.

## [8.1.1 · Ripple](https://github.com/NkShawa/NkShawa-Ripple/releases/tag/v8.1.1)

- Le pays, la langue, le codec et le débit remplacent les étiquettes non vérifiées de Radio Browser. Le bouton de Radio Bayraktar ouvre son site officiel sans lancer la lecture.

## [8.1.0 · Ripple](https://github.com/NkShawa/NkShawa-Ripple/releases/tag/v8.1.0)

- Le premier lancement propose [85 options de langue et d’écriture](LANGUAGES.md), la connexion facultative à Google et une visite guidée. L’anglais est présélectionné. Le biélorusse porte le drapeau blanc-rouge-blanc et les deux écritures du tatar de Crimée une tamga dorée sur fond bleu.
- Ajout de la recherche Radio Browser, des fiches de radios musicales et du direct pour les radios d’information et de débats compatibles. Les tests couvrent les traductions, la recherche et le démarrage et l’arrêt d’un flux local.

## [8.0.0 · Ripple](https://github.com/NkShawa/NkShawa-Ripple/releases/tag/v8.0.0)

Première version pour Windows x64 dans ce dépôt.

- Les mentions J’aime sur YouTube Music restent associées au bon titre après un changement de piste. La limite de 250 titres disparaît. Les favoris locaux restent distincts. La lecture du profil est relancée en cas d’erreur passagère. Les réglages permettent de vérifier la connexion, de se reconnecter ou de dissocier Google.
- Interface Slint avec thèmes, arrière-plans inspirés des pochettes, animations Fluid, file et mini-lecteur. Le studio propose AI DJ, fondu enchaîné, éditeur LRC et statistiques. Ajout de Discord Rich Presence, de la télécommande réseau et des raccourcis Windows.
- Le ZIP inclut Python et le guide ukrainien. La somme de contrôle est séparée. Le dépôt contient les ressources Slint, les tests et le script de création du paquet. Le chemin de Python pour Hybrid Demucs se règle avec `NKSHAWA_STUDIO_PYTHON`.
