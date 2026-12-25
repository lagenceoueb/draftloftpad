# Développer draftLoftPad

## Ce que l’on va faire

Installer les outils, lancer l’application depuis son code, passer les contrôles, puis fabriquer un installeur.

## Pourquoi deux langages

Tauri assemble deux parties. L’interface est une page web (HTML, CSS, TypeScript) affichée par le moteur web du système : WebView2 sous Windows, WebKit sous macOS. L’application n’embarque donc pas de navigateur, ce qui la garde légère. Le programme qui lit et écrit les fichiers est en Rust, un langage compilé dont le compilateur refuse beaucoup d’erreurs de mémoire et de cas oubliés.

Les deux parties se parlent par des commandes. L’interface appelle `api.sync()`, Tauri transmet, et la fonction Rust `sync` répond.

| Dossier             | Contenu                                                             |
| ------------------- | ------------------------------------------------------------------- |
| `crates/core`       | Le cœur : notes, synchronisation, import, recherche, et leurs tests |
| `src-tauri`         | La fenêtre et les commandes, sans règle métier                      |
| `ui`                | L’interface et ses tests                                            |
| `scripts`           | La préparation d’une version à publier                              |
| `.github/workflows` | Les contrôles lancés par GitHub                                     |

Pour comprendre la synchronisation, lisez `crates/core/tests/sync.rs` : chaque test raconte une situation. Le code se trouve dans `crates/core/src/sync.rs`.

## Prérequis

- [Node.js](https://nodejs.org/) 22.13 ou suivant, pour l’interface ;
- [Rust](https://rustup.rs/) 1.95 ou suivant ;
- sous Windows, les « Outils de génération C++ » de Visual Studio, que l’installeur de Rust propose ;
- sous macOS, les outils en ligne de commande d’Apple.

## Comment

Toutes les commandes se lancent sur votre ordinateur, dans un terminal ouvert à la racine du projet. Sous Windows, prenez PowerShell ou Git Bash.

Télécharger les bibliothèques de l’interface, une seule fois :

```sh
npm ci
```

Lancer l’application. La première compilation prend plusieurs minutes, les suivantes quelques secondes. Une modification de l’interface s’affiche aussitôt :

```sh
npm run app
```

Ne travaillez pas sur vos vraies notes. Pour isoler les essais, donnez à l’application un dossier de données à part. Dans Git Bash ou sous macOS :

```sh
DRAFTLOFTPAD_DATA=./target/essai npm run app
```

Passer les contrôles de l’interface (mise en forme, types, ESLint, Stylelint, HTML, tests) :

```sh
npm run check:ui
```

Passer ceux du code Rust. Clippy relit le code et signale les maladresses, chaque avertissement compte comme une erreur. Construisez d’abord l’interface avec `npm run build`, car Rust l’intègre au programme :

```sh
npm run check:rust
```

Chercher les failles connues des bibliothèques Rust, après avoir installé l’outil avec `cargo install cargo-audit --locked` :

```sh
cargo audit
```

Fabriquer l’installeur de votre système. Il arrive dans `target/release/bundle` :

```sh
npm run installer
```

## Installeurs des trois systèmes

Un ordinateur ne fabrique que l’installeur de son propre système. GitHub peut produire les trois : dans l’onglet « Actions » du dépôt, choisissez « Installeurs », puis « Run workflow » et le système voulu. Les fichiers se téléchargent en bas de la page du résultat, pendant 30 jours.

## Publier une version

### Ce que l’on va faire

Changer le numéro, laisser GitHub fabriquer et signer les paquets, relire le brouillon, puis le publier.

### Pourquoi une signature

L’application télécharge ses mises à jour et les installe. Avant d’installer, elle vérifie que le paquet a été signé avec notre clé privée, à l’aide de la clé publique inscrite dans `src-tauri/tauri.conf.json`. Un paquet modifié en route, ou signé par quelqu’un d’autre, est refusé. Cette signature ne remplace pas les certificats de Microsoft et d’Apple : les avertissements du premier lancement restent.

La clé privée ne va jamais dans le dépôt. Si vous la perdez, les applications installées refuseront les versions suivantes, et chacun devra réinstaller à la main. Gardez-en une copie hors de l’ordinateur.

### Prérequis

- la clé publique dans `src-tauri/tauri.conf.json`, au champ `pubkey` ;
- dans les réglages du dépôt, sous « Secrets and variables » puis « Actions », deux secrets : `TAURI_SIGNING_PRIVATE_KEY` (le contenu du fichier de la clé privée) et `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` (son mot de passe).

La commande suivante crée les deux clés, sur votre ordinateur, dans un terminal ouvert à la racine du projet. Elle demande un mot de passe :

```sh
npx tauri signer generate -w ~/.tauri/draftloftpad.key
```

### Comment

1. Changez le numéro dans `package.json` et dans `Cargo.toml`. Un test refuse deux numéros différents.
2. Décrivez la version dans `CHANGELOG.md`. L’application affiche ce texte à ceux qui cherchent une mise à jour.
3. Fusionnez dans `main`.
4. Dans l’onglet « Actions », choisissez « Version », puis « Run workflow ». Comptez une demi-heure.
5. Ouvrez « Releases ». Le brouillon contient les installeurs et `latest.json`, le fichier que lit l’application.
6. Installez le paquet de votre système et essayez-le.
7. Cliquez sur « Edit », puis sur « Publish release ». Laissez la case « Set as a pre-release » vide : l’application ne voit pas les préversions.

Tant que le brouillon n’est pas publié, personne d’autre ne le voit et aucune application ne le propose.
