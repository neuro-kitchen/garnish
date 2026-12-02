// garnish's own page scripts, loaded by the shared start page (kitchen-web `web/start/`,
// `app.json` → `scripts`) after kitchen-transport.js and before the app: picking files or a folder
// for a page that runs alone, and files dropped on the page (as dsp-kitchen's page.js).
//
// Each resolves to [{path, file}] (a path inside what was picked), or null when the user cancels;
// the app hands them to its engine worker, which reads only the parts it needs (nothing is
// uploaded).

const MAX = 200000, DEPTH = 10;

// Files with the page's own chooser (every browser): tables (.csv, .parquet, …) or a folder (.zarr)
window.garnishPickFiles = (folder) =>
  new Promise((resolve) => {
    const input = document.createElement("input");
    input.type = "file";
    input.multiple = true;
    if (folder) input.webkitdirectory = true;
    else input.accept = ".csv,.tsv,.txt,.parquet,.arrow,.ipc,.feather,.json,.ndjson,.jsonl";
    input.addEventListener("change", () => {
      const files = [...input.files].map((file) => ({ path: file.webkitRelativePath || file.name, file }));
      resolve(files.length ? files : null);
    });
    input.addEventListener("cancel", () => resolve(null));
    input.click();
  });

// A folder with the File System Access API (Chrome, Edge): names first, then the Files in batches
// (a File is a handle: nothing is read until asked)
if (window.showDirectoryPicker) {
  window.garnishPickFolder = async () => {
    let root;
    try {
      root = await window.showDirectoryPicker({ mode: "read" });
    } catch {
      return null;
    }
    const handles = [];
    const walk = async (dir, prefix, depth) => {
      for await (const [name, handle] of dir.entries()) {
        if (handles.length >= MAX) return;
        if (handle.kind === "file") handles.push([`${prefix}/${name}`, handle]);
        else if (!name.startsWith(".") && depth < DEPTH) await walk(handle, `${prefix}/${name}`, depth + 1);
      }
    };
    await walk(root, root.name, 0);
    const out = [];
    for (let i = 0; i < handles.length; i += 512) {
      out.push(...(await Promise.all(handles.slice(i, i + 512).map(async ([path, h]) => ({ path, file: await h.getFile() })))));
    }
    return out;
  };
}

// Something dropped on the page: its files with their paths, handed to the app
// (`window.garnishDrop`, set by the app when it starts). Folders are walked, hidden ones skipped.
{
  const hint = document.createElement("div");
  hint.textContent = "Drop to open it in this browser (nothing is uploaded)";
  hint.style.cssText =
    "position:fixed;inset:12px;display:none;place-items:center;border:2px dashed var(--accent);border-radius:12px;" +
    "background:color-mix(in srgb, var(--bg) 85%, transparent);color:var(--fg);font:16px system-ui,sans-serif;z-index:10;pointer-events:none";
  document.body.append(hint);
  const files = (dragged) => [...(dragged?.types ?? [])].includes("Files");
  let depth = 0;
  window.addEventListener("dragenter", (e) => { if (files(e.dataTransfer)) { depth++; hint.style.display = "grid"; } }, true);
  window.addEventListener("dragleave", () => { if (--depth <= 0) { depth = 0; hint.style.display = "none"; } }, true);
  window.addEventListener("dragover", (e) => { if (files(e.dataTransfer)) e.preventDefault(); }, true);
  window.addEventListener("drop", (e) => {
    if (!files(e.dataTransfer)) return;
    e.preventDefault();
    depth = 0;
    hint.style.display = "none";
    const roots = [...e.dataTransfer.items].map((i) => i.webkitGetAsEntry?.()).filter(Boolean);
    const out = [];
    const fileOf = (entry) => new Promise((ok, fail) => entry.file(ok, fail));
    const children = (dir) => new Promise((ok, fail) => {
      const reader = dir.createReader(), all = [];
      const next = () => reader.readEntries((batch) => (batch.length ? (all.push(...batch), next()) : ok(all)), fail);
      next();
    });
    const walk = async (entry, prefix, level) => {
      if (out.length >= MAX) return;
      const path = prefix ? `${prefix}/${entry.name}` : entry.name;
      if (entry.isFile) out.push({ path, entry });
      else if (entry.isDirectory && !entry.name.startsWith(".") && level < DEPTH) {
        for (const child of await children(entry)) await walk(child, path, level + 1);
      }
    };
    (async () => {
      for (const root of roots) await walk(root, "", 0);
      const picked = [];
      for (let i = 0; i < out.length; i += 512) {
        picked.push(...(await Promise.all(out.slice(i, i + 512).map(async ({ path, entry }) => ({ path, file: await fileOf(entry) })))));
      }
      window.garnishDrop?.(picked);
    })().catch((err) => console.error("drop:", err));
  }, true);
}
