export const $ = (id) => document.getElementById(id);

export const src = (id) => $(`source-${id}`).textContent.trim();

export function decodeBase64(id) {
  const raw = atob($(id).textContent.trim());
  const bytes = new Uint8Array(raw.length);
  for (let i = 0; i < raw.length; i++) {
    bytes[i] = raw.charCodeAt(i);
  }
  return bytes;
}

export async function decodeImage(id, mimeType) {
  const img = new Image();
  img.src = `data:${mimeType};base64,${$(id).textContent.trim()}`;
  await img.decode();
  return img;
}

export function isEditableTarget(target) {
  if (!target) return false;
  const tag = target.tagName;
  return tag === "INPUT" || tag === "SELECT" || tag === "TEXTAREA";
}

export function triggerDownload(data, filename, mimeType) {
  const url = URL.createObjectURL(new Blob([data], { type: mimeType }));
  const link = document.createElement("a");
  link.href = url;
  link.download = filename;
  link.click();
  setTimeout(() => URL.revokeObjectURL(url), 2000);
}
