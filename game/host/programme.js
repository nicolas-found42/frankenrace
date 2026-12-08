import { LANGUAGE_ROLES } from "./constants.js";
import { $, decodeBase64, src, triggerDownload } from "./dom.js";

export function setupProgramme({ livery, metrics, coreWitness }) {
  const proofFields = new Map();
  let nextProofAt = 0;

  function refreshProof() {
    for (const [name, node] of proofFields) {
      const calls = metrics[name] || 0;
      const entry = coreWitness[name];
      const label = entry
        ? `Executed · ${entry}()`
        : calls
          ? `Executed · ${calls.toLocaleString()} measured calls`
          : "Awaiting first call";
      if (node.textContent !== label) node.textContent = label;
    }
  }

  for (const { name, id, job } of LANGUAGE_ROLES) {
    const item = document.createElement("details");
    const title = document.createElement("summary");
    const role = document.createElement("small");
    const proof = document.createElement("output");
    title.textContent = name;
    role.textContent = job;
    proof.className = "language-proof";
    proofFields.set(name, proof);
    item.append(title, role, proof);
    item.addEventListener("toggle", () => {
      if (!item.open || item.dataset.loaded) return;
      item.dataset.loaded = "1";
      refreshProof();
      if (id === "piet") {
        const img = livery.cloneNode();
        img.alt = "Executable proximity livery shared by all four cars";
        item.append(img);
      } else {
        const pre = document.createElement("pre");
        pre.tabIndex = 0;
        pre.textContent = src(id);
        item.append(pre);
      }
    });
    $("languages").append(item);
  }

  function setPane(showProgramme) {
    if (showProgramme) refreshProof();
    $("timing-pane").hidden = showProgramme;
    $("programme-pane").hidden = !showProgramme;
    $("timing-tab").setAttribute("aria-pressed", String(!showProgramme));
    $("programme-tab").setAttribute("aria-pressed", String(showProgramme));
  }

  $("timing-tab").onclick = () => setPane(false);
  $("programme-tab").onclick = () => setPane(true);
  $("wall-toggle").onclick = () => {
    const opened = document.body.classList.toggle("wall-open");
    $("wall-toggle").setAttribute("aria-expanded", String(opened));
    $("wall-toggle").textContent = opened ? "Close" : "Pit wall";
  };
  $("read-research").onclick = () => $("research-dialog").showModal();
  $("get-tools").onclick = () => {
    triggerDownload(
      decodeBase64("roundtrip-tools"),
      "frankenrace-sources.zip",
      "application/zip",
    );
  };

  return {
    tick() {
      if ($("programme-pane").hidden || performance.now() <= nextProofAt) return;
      refreshProof();
      nextProofAt = performance.now() + 300;
    },
  };
}
