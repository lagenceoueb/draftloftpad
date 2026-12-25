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

## Installeurs des deux systèmes

Un ordinateur ne fabrique que l’installeur de son propre système. GitHub peut produire les deux : dans l’onglet « Actions » du dépôt, choisissez « Installeurs », puis « Run workflow » et le système voulu. Les fichiers se téléchargent en bas de la page du résultat, pendant 30 jours.
