// Copiar o código da build: a única escrita do app fora dos arquivos dele (CLAUDE.md), só no clique.

/** Copia o texto; `false` se o sistema recusou. */
export async function copyText(text: string): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    // WebView sem a API (ou sem permissão): o jeito antigo, com uma caixa de texto escondida.
    const box = document.createElement("textarea");
    box.value = text;
    box.setAttribute("readonly", "");
    box.style.position = "fixed";
    box.style.opacity = "0";
    document.body.appendChild(box);
    box.select();
    let ok = false;
    try {
      ok = document.execCommand("copy");
    } catch {
      ok = false;
    }
    box.remove();
    return ok;
  }
}
