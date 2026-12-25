/** Aperçu Markdown. Le HTML saisi dans une note est affiché, jamais exécuté. */
import MarkdownIt from "markdown-it";

const parser = new MarkdownIt({ html: false, linkify: false, typographer: false })
  // Une image distante déclencherait une requête réseau à l'ouverture.
  .disable("image");

/** Le titre de la note est de niveau 2 : ceux du texte commencent à 3. */
const HEADING_SHIFT = 2;

parser.core.ruler.push("shift_headings", (state) => {
  for (const token of state.tokens) {
    if (token.type === "heading_open" || token.type === "heading_close") {
      token.tag = `h${Math.min(6, Number(token.tag.slice(1)) + HEADING_SHIFT)}`;
    }
  }
});

export function renderMarkdown(text: string): DocumentFragment {
  const template = document.createElement("template");
  template.innerHTML = parser.render(text);
  return template.content;
}
