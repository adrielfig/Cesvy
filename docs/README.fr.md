<div align="center">

<img src="../assets/cesvy.png" width="96" alt="">

# Cesvy

Un gestionnaire de presse-papiers léger et élégant pour Windows, avec aperçu, recherche et collage dans l’ordre.

[![Release](https://img.shields.io/github/v/release/adrielfig/Cesvy?color=7aa2f7)](https://github.com/adrielfig/Cesvy/releases/latest)
![Windows](https://img.shields.io/badge/Windows-x64%20%7C%20x86%20%7C%20ARM64-3b6ea8)
[![License: MIT](https://img.shields.io/badge/license-MIT-4c9a6a)](../LICENSE)

<a href="../README.md">English</a> · <a href="README.de.md">Deutsch</a> · <a href="README.es.md">Español</a> · <b>Français</b> · <a href="README.pt-BR.md">Português (Brasil)</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.ja.md">日本語</a> · <a href="README.ko.md">한국어</a>

<img src="../assets/preview/fr.png" width="820" alt="La fenêtre de Cesvy">

**[Télécharger](https://github.com/adrielfig/Cesvy/releases/latest)**

</div>

## Fonctions

- **Tout ce que vous copiez.** Le texte avec sa mise en forme, les liens, les images et les fichiers, avec une recherche et des éléments épinglés. Vous choisissez combien en garder, jusqu’à 10 000.
- **Vous décidez de ce qui reste.** Supprimez les anciens éléments après quelques jours, ignorez les programmes de votre choix ou faites une pause. Les éléments épinglés restent toujours. Vous choisissez aussi la taille maximale d’un texte ou d’une image.
- **Aperçu avec la barre d’espace.** Pages PDF, images, vidéos, musique à écouter, code, Markdown, dossiers et l’icône de tout autre fichier, avec son nom, son chemin, sa taille, ses dates et ce que l’on sait d’autre, comme la durée, les dimensions ou l’auteur.
- **Coller dans l’ordre.** Mettez plusieurs éléments en file et collez le suivant à chaque appui sur un raccourci. Ou laissez tout ce que vous copiez rejoindre la file.
- **Windows+V.** Cesvy peut remplacer l’historique du presse-papiers de Windows.
- **À votre goût.** Six thèmes, quatre modes, de Minimal à Complet, une taille de 75 % à 200 %, vos propres raccourcis et une fenêtre qui s’ouvre à la souris, au centre, sur n’importe quel bord ou là où vous l’avez laissée.
- **Chiffré.** L’historique reste sur votre PC, et seul votre utilisateur Windows peut l’ouvrir. Avec un mot de passe, il ne s’ouvre qu’une fois celui-ci tapé.
- **Exporter et importer.** Enregistrez l’historique en fichiers texte et image ordinaires, ou en un seul fichier avec mot de passe, comme sauvegarde ou pour un autre PC.
- **Léger.** Un petit programme, sans rien à installer. Il ne fait rien tant que vous ne copiez rien et n’utilisez aucun raccourci. Il ne va en ligne que pour rechercher une nouvelle version, une fois par jour ou lorsque vous appuyez sur le bouton.
- **Toujours à jour.** Cesvy installe lui-même les nouvelles versions, vérifie qu’elles sont arrivées entières et les ouvre quand vous ne l’utilisez pas. Vous pouvez désactiver cela dans les réglages.
- **Jamais vos mots de passe.** Ce qui vient des gestionnaires de mots de passe et des authentificateurs n’est ni affiché ni enregistré, et aucun réglage ne change cela. Ctrl+V le colle toujours.
- **8 langues.** Anglais, allemand, espagnol, français, portugais, chinois, japonais et coréen.

<img src="../assets/themes.png" width="820" alt="Les six thèmes">

## Pour commencer

1. Téléchargez la [dernière version](https://github.com/adrielfig/Cesvy/releases/latest) et placez-la dans son propre dossier : `Cesvy.exe` pour la plupart des PC, `Cesvy-x86.exe` pour Windows 32 bits ou `Cesvy-arm64.exe` pour les PC à processeur ARM, comme Snapdragon.
2. Ouvrez-le. Une petite configuration demande le thème, la taille de l’historique, le mot de passe et d’autres choix. Son icône apparaît dans la zone de notification, à côté de l’horloge.
3. Appuyez sur **Ctrl+Alt+V**, choisissez un élément et appuyez sur Entrée.

<img src="../assets/setup/fr.png" width="820" alt="La configuration de Cesvy en trois étapes">

Conçu pour Windows 10 et 11. Les versions x64 et x86 ont été testées sous Windows 10, et celle pour ARM64 seulement par des tests automatiques. Le programme n’est pas signé, Windows peut donc afficher un avertissement la première fois. Les réglages sont dans `cesvy.ini` et l’historique dans le dossier `history`, à côté du programme. La limite de taille d’un texte ou d’une image va jusqu’à 500 Mo, ou 64 Mo dans la version x86.

## Touches

| Touche | Effet |
| --- | --- |
| `Ctrl+Alt+V` | Ouvrir Cesvy |
| `Ctrl+Alt+B` | Coller l’élément suivant de la file |
| `Enter`, `Shift+Enter` | Coller, ou coller sans mise en forme |
| `Space` | Aperçu |
| `Ctrl+Enter`, `Ctrl+Click` | Ajouter à la file ou retirer |
| `Ctrl+1` … `Ctrl+9` | Coller l’un des neuf premiers éléments |
| `Ctrl+P`, `Delete` | Épingler, ou supprimer |
| `Tab` | Changer d’onglet |
| `Ctrl+,` | Paramètres |

## Comment les mots de passe sont reconnus

- L’application qui a copié, le titre de sa fenêtre ou le site est un gestionnaire de mots de passe ou un authentificateur connu, comme Bitwarden, 1Password, KeePass ou Authy.
- La copie vient d’une extension ou d’une page du navigateur lui-même. Chrome, Edge, Brave et d’autres indiquent d’où vient une copie. Cela écarte toutes les extensions, car rien n’indique lesquelles gardent des mots de passe. Dans Vivaldi, dont la fenêtre elle-même compte comme une extension, seules les adresses sont conservées depuis la barre d’adresse et les réglages.
- L’application elle-même a marqué la copie comme privée.
- Le navigateur n’indique pas la page, comme Firefox, et le texte ressemble à un mot de passe généré ou à un code de connexion. C’est une supposition : elle peut écarter d’autres textes et ne remarque pas un mot de passe fait de mots courants.

Un mot de passe copié d’ailleurs, par exemple d’un fichier texte, est gardé comme n’importe quel texte.

## Comment l’historique est protégé

- Chaque élément est chiffré avec AES-256-GCM. La clé est aléatoire, et Windows ne la garde que pour votre utilisateur, avec un secret de Cesvy.
- Sans mot de passe, cela arrête les autres utilisateurs, les autres ordinateurs et les programmes qui demandent seulement à Windows d’ouvrir les fichiers. Un programme de votre propre utilisateur, fait pour lire Cesvy, le pourrait encore. Avec un mot de passe, les fichiers ne s’ouvrent pas sans lui. Tant que Cesvy est ouvert et déverrouillé, la clé est dans sa mémoire.
- Un fichier ne remplace l’ancien qu’une fois entier sur le disque. La clé et les réglages ont une deuxième copie.
- Un mot de passe oublié ne peut pas être récupéré. Pour recommencer, fermez Cesvy et supprimez le dossier `history`.
- Après une réinstallation de Windows, ou sur un autre PC, le dossier `history` ne s’ouvre pas. Avant cela, exportez-le vers un fichier protégé.

## Windows+V

Dans les réglages, appuyez sur le bouton de « Ouvrir Cesvy », puis sur Windows+V. Cesvy demande à Windows, dans le registre de votre utilisateur, de libérer Windows+V, puis redémarre la barre des tâches et les dossiers ouverts. Si vous choisissez d’autres touches, il est rendu à Windows. Faites-le avant de supprimer Cesvy, sinon Windows+V ne fera rien.

## Mesures

| État | CPU (un cœur) | Mémoire privée | Working set |
| --- | ---: | ---: | ---: |
| En attente, avant l’ouverture | 0.000% | 1.7 MB | 0.1 MB |
| En attente, après ouverture et fermeture | 0.000% | 4.7 MB | 1.2 MB |

Version 1.0.0, mesurée pendant 10 secondes dans chaque état sur un Intel Core i5-2400 sous Windows 10. Les aperçus de fichiers peuvent laisser jusqu’à environ 10 Mo occupés. La recherche d’une nouvelle version laisse environ 2,5 Mo de plus en mémoire. Pour mesurer le vôtre, avec PowerShell 7 :

```powershell
.\scripts\benchmark.ps1
```

## Compiler

Il faut [Rust](https://rustup.rs) 1.95 ou plus récent et les outils C++ de Visual Studio.

```powershell
git clone https://github.com/adrielfig/Cesvy.git
cd Cesvy
cargo test
cargo build --release
```

Le programme est créé dans `target\release\cesvy.exe`. Pour ajouter une langue, modifiez `src/i18n.rs` ; pour un thème, `src/theme.rs`. Le compilateur signale ce qui manque.

## Licence

[MIT](../LICENSE) : utilisez, modifiez, partagez et vendez librement, en gardant la mention de copyright.
