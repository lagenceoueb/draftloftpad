//! Structures de données partagées par tout le cœur.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::text;

/// Instant en millisecondes depuis le 1er janvier 1970 (UTC).
pub type Millis = i64;

/// Identifiant d'une note.
pub type NoteId = String;

/// Identifiant réservé au dossier échangé avec le téléphone.
pub const PHONE_FOLDER: &str = "telephone";

/// Sens de circulation entre un dossier et l'application.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Direction {
    /// Les changements circulent dans les deux sens.
    #[default]
    Both,
    /// Le dossier alimente l'application, qui n'y écrit rien.
    FolderToApp,
    /// L'application alimente le dossier, dont les changements sont ignorés.
    AppToFolder,
}

impl Direction {
    /// L'application lit-elle les changements du dossier ?
    #[must_use]
    pub fn reads(self) -> bool {
        self != Self::AppToFolder
    }

    /// L'application écrit-elle dans le dossier ?
    #[must_use]
    pub fn writes(self) -> bool {
        self != Self::FolderToApp
    }
}

/// Dossier choisi par l'utilisateur sur cet ordinateur.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Folder {
    /// Identifiant tiré du nom : le même nom relie deux ordinateurs.
    pub id: String,
    /// Nom affiché.
    pub name: String,
    /// Chemin absolu, ou relatif au dossier de données (clé USB).
    pub path: PathBuf,
    /// Sens par défaut des notes de ce dossier.
    #[serde(default)]
    pub direction: Direction,
    /// Une note portant l'un de ces tags est rattachée d'office.
    #[serde(default)]
    pub rule_tags: Vec<String>,
    /// Une note de l'un de ces carnets est rattachée d'office.
    #[serde(default)]
    pub rule_notebooks: Vec<String>,
    /// Écrire les tags en tête de fichier pour Obsidian.
    #[serde(default)]
    pub write_tags: bool,
    /// Sous-dossier où créer les nouveaux fichiers, vide pour la racine.
    #[serde(default)]
    pub inbox: String,
    /// L'utilisateur sait que les règles de ce dossier retirent des notes du
    /// téléphone, et l'accepte.
    #[serde(default)]
    pub rules_approved: bool,
}

impl Folder {
    /// S'agit-il du dossier échangé avec le téléphone ?
    #[must_use]
    pub fn is_phone(&self) -> bool {
        self.id == PHONE_FOLDER
    }
}

/// Réglages propres à cet ordinateur.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// Dossiers suivis, celui du téléphone compris.
    pub folders: Vec<Folder>,
    /// Envoyer d'office les nouvelles notes vers le téléphone.
    pub new_notes_to_phone: bool,
    /// Case montrée dans chaque note, pour y écrire un tag.
    pub tag_box: Option<TagBox>,
}

/// Tag qu'une case écrit dans le texte des notes. Une vue d'Obsidian peut
/// ainsi les réunir sans que leur fichier change de dossier.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TagBox {
    /// Le tag, sans `#`.
    pub tag: String,
    /// Nom de la vue où ces notes apparaissent, vide s'il n'y en a pas.
    pub name: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            folders: Vec::new(),
            new_notes_to_phone: true,
            tag_box: None,
        }
    }
}

/// Emplacement d'une note, connu de tous les ordinateurs.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Placement {
    /// Identifiant du dossier.
    pub folder: String,
    /// Chemin dans le dossier, avec des `/` et des accents composés (NFC).
    pub path: String,
}

/// Lien entre une note et un fichier de cet ordinateur.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Link {
    /// Dossier et chemin du fichier.
    #[serde(flatten)]
    pub at: Placement,
    /// Empreinte du texte lors du dernier accord entre note et fichier.
    /// Absente tant que le fichier n'a pas été écrit ou comparé.
    pub base: Option<String>,
    /// Sens propre à cette note, à la place de celui du dossier.
    #[serde(default)]
    pub direction: Option<Direction>,
    /// En-tête YAML du fichier, conservé tel quel et jamais montré.
    #[serde(default)]
    pub frontmatter: Option<String>,
    /// Tags écrits par l'application dans cet en-tête.
    #[serde(default)]
    pub written_tags: Vec<String>,
    /// Première synchronisation où le fichier manquait.
    #[serde(default)]
    pub missing_since: Option<Millis>,
    /// Lien abandonné : le fichier reste en place et n'est plus suivi.
    #[serde(default)]
    pub released: bool,
}

impl Link {
    pub(crate) fn new(folder: &str, path: String) -> Self {
        Self {
            at: Placement {
                folder: folder.to_owned(),
                path,
            },
            base: None,
            direction: None,
            frontmatter: None,
            written_tags: Vec::new(),
            missing_since: None,
            released: false,
        }
    }
}

/// Règle qui a rangé une note : elle y reste tant qu'elle en porte le nom.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppliedRule {
    /// Identifiant du dossier.
    pub folder: String,
    /// Tag ou carnet qui a déclenché la règle.
    pub label: String,
    /// Le nom est celui d'un carnet.
    #[serde(default)]
    pub notebook: bool,
    /// Le tag était écrit dans le texte, donc peut-être en cours de saisie.
    #[serde(default)]
    pub typed: bool,
}

/// Emplacement que la note a quitté. Un fichier qui y revient est le sien.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Departure {
    /// Dossier et chemin quittés.
    #[serde(flatten)]
    pub at: Placement,
    /// Empreinte du texte au moment du départ, si le fichier a été lu.
    #[serde(default)]
    pub base: Option<String>,
    /// Date du départ.
    pub since: Millis,
}

/// Deux textes concurrents entre lesquels l'utilisateur doit choisir.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Conflict {
    /// Fichier d'où vient l'autre texte ; absent s'il vient de l'éditeur.
    pub source: Option<Placement>,
    /// L'autre texte.
    pub other_text: String,
}

/// Couleur de fond d'une note : celles de Quillpad 1.5.17.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase", from = "String")]
#[allow(missing_docs)] // Le nom dit la couleur.
pub enum NoteColor {
    #[default]
    Default,
    Red,
    Orange,
    Yellow,
    Green,
    Teal,
    Cyan,
    Blue,
    Purple,
    Pink,
    Brown,
    Gray,
}

impl From<String> for NoteColor {
    /// Une couleur inconnue, venue d'une version future, devient `Default`.
    fn from(name: String) -> Self {
        match name.to_lowercase().as_str() {
            "red" => Self::Red,
            "orange" => Self::Orange,
            "yellow" => Self::Yellow,
            "green" => Self::Green,
            "teal" => Self::Teal,
            "cyan" => Self::Cyan,
            "blue" => Self::Blue,
            "purple" => Self::Purple,
            "pink" => Self::Pink,
            "brown" => Self::Brown,
            "gray" => Self::Gray,
            _ => Self::Default,
        }
    }
}

/// Une note et tout ce que cet ordinateur en sait.
#[allow(clippy::struct_excessive_bools)] // États indépendants, sans combinaison interdite.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    /// Identifiant, identique sur tous les ordinateurs pour un même fichier.
    pub id: NoteId,
    /// Titre exact, y compris les signes interdits dans un nom de fichier.
    pub title: String,
    /// Texte Markdown.
    pub text: String,
    /// Numéro de version, augmenté à chaque changement du texte.
    #[serde(default)]
    pub revision: u64,
    /// Tags.
    #[serde(default)]
    pub tags: Vec<String>,
    /// Carnet.
    #[serde(default)]
    pub notebook: Option<String>,
    /// Couleur de fond.
    #[serde(default)]
    pub color: NoteColor,
    /// Note épinglée en tête de liste.
    #[serde(default)]
    pub pinned: bool,
    /// Note archivée.
    #[serde(default)]
    pub archived: bool,
    /// Date de création.
    pub created_at: Millis,
    /// Dernier changement du titre ou du texte.
    pub modified_at: Millis,
    /// Dernier changement des tags, du carnet, de la couleur ou des
    /// emplacements.
    /// Zéro tant que personne n'y a touché.
    #[serde(default)]
    pub meta_modified_at: Millis,
    /// Le texte vient d'un fichier et n'a pas été repris ici depuis.
    #[serde(default)]
    pub received: bool,
    /// La note participe-t-elle à la synchronisation ?
    #[serde(default = "enabled")]
    pub sync_enabled: bool,
    /// La note attend un titre et une pause d'écriture avant son envoi.
    #[serde(default)]
    pub phone_pending: bool,
    /// L'utilisateur garde la note dans l'application : ni règle ni envoi
    /// automatique ne lui crée de fichier.
    #[serde(default)]
    pub local_only: bool,
    /// Fichiers liés sur cet ordinateur : un seul, sauf pendant un
    /// déplacement ou tant que deux anciennes copies ne sont pas réunies.
    #[serde(default)]
    pub links: Vec<Link>,
    /// Emplacements connus par un autre ordinateur, sans fichier ici.
    #[serde(default)]
    pub remote_placements: Vec<Placement>,
    /// Dossiers d'où l'utilisateur a retiré la note malgré une règle.
    #[serde(default)]
    pub detached_from: Vec<String>,
    /// Règle à l'origine de l'emplacement actuel.
    #[serde(default)]
    pub ruled_by: Option<AppliedRule>,
    /// Emplacements quittés, un par dossier au plus.
    #[serde(default)]
    pub departures: Vec<Departure>,
    /// Conflit en attente.
    #[serde(default)]
    pub conflict: Option<Conflict>,
    /// Date de mise à la corbeille.
    #[serde(default)]
    pub trashed_at: Option<Millis>,
    /// Dossiers où recréer la note si elle sort de la corbeille.
    #[serde(default)]
    pub restore_to: Vec<String>,
    /// Note effacée pour de bon, gardée le temps que son fichier disparaisse.
    #[serde(default)]
    pub purged: bool,
}

fn enabled() -> bool {
    true
}

impl Note {
    pub(crate) fn new(id: NoteId, title: String, text: String, now: Millis) -> Self {
        Self {
            id,
            title,
            text,
            revision: 0,
            tags: Vec::new(),
            notebook: None,
            color: NoteColor::Default,
            pinned: false,
            archived: false,
            created_at: now,
            modified_at: now,
            meta_modified_at: 0,
            received: false,
            sync_enabled: true,
            phone_pending: false,
            local_only: false,
            links: Vec::new(),
            remote_placements: Vec::new(),
            detached_from: Vec::new(),
            ruled_by: None,
            departures: Vec::new(),
            conflict: None,
            trashed_at: None,
            restore_to: Vec::new(),
            purged: false,
        }
    }

    /// La note est-elle hors de la corbeille ?
    #[must_use]
    pub fn is_live(&self) -> bool {
        self.trashed_at.is_none()
    }

    /// Lien suivi vers ce dossier.
    #[must_use]
    pub fn link(&self, folder: &str) -> Option<&Link> {
        self.links
            .iter()
            .find(|link| link.at.folder == folder && !link.released)
    }

    /// Départ enregistré depuis cet emplacement.
    pub(crate) fn departure(&self, at: &Placement) -> Option<&Departure> {
        self.departures.iter().find(|departure| &departure.at == at)
    }

    /// Tags du champ « Tags », puis ceux écrits dans le texte (`#roman`).
    #[must_use]
    pub fn all_tags(&self) -> Vec<String> {
        let mut tags = self.tags.clone();
        for tag in text::hashtags(&self.text) {
            if !tags.iter().any(|known| text::same_label(known, &tag)) {
                tags.push(tag);
            }
        }
        tags
    }

    pub(crate) fn link_mut(&mut self, folder: &str) -> Option<&mut Link> {
        self.links
            .iter_mut()
            .find(|link| link.at.folder == folder && !link.released)
    }

    pub(crate) fn set_text(&mut self, text: String, now: Millis) {
        self.text = text;
        self.revision += 1;
        self.modified_at = now;
        self.received = false;
    }

    /// Mémorise un changement d'attribut, en restant après le précédent
    /// même si l'horloge de l'ordinateur a reculé.
    pub(crate) fn touch(&mut self, now: Millis) {
        self.meta_modified_at = now.max(self.meta_modified_at + 1);
    }
}
