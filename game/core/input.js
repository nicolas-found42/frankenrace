const GAME_KEY_CODES = {
  ArrowUp: 1,
  ArrowDown: 1,
  ArrowLeft: 1,
  ArrowRight: 1,
  KeyW: 1,
  KeyA: 1,
  KeyS: 1,
  KeyD: 1,
  Space: 1,
  KeyR: 1,
  KeyM: 1,
  Enter: 1,
};

function isEditableTarget(target) {
  if (!target) return false;
  const tag = target.tagName;
  return tag === "INPUT" || tag === "SELECT" || tag === "TEXTAREA";
}

function isActivatableTarget(target) {
  if (!target) return false;
  const tag = target.tagName;
  return tag === "BUTTON" || tag === "SUMMARY" || tag === "A";
}

function createInput(audio, onReset) {
  const keys = {};

  window.addEventListener(
    "keydown",
    function (e) {
      if (e.ctrlKey || e.metaKey || e.altKey) return;
      if (Weekend.modalOpen || Weekend.replayOpen) return;
      const code = e.code || "";
      const k = (e.key || "").toLowerCase();
      if (isEditableTarget(e.target)) return;
      if (
        isActivatableTarget(e.target) &&
        (code === "Enter" || code === "Space" || k === " " || k === "enter")
      ) {
        return;
      }
      if (
        GAME_KEY_CODES[code] ||
        k === " " ||
        k === "w" ||
        k === "a" ||
        k === "s" ||
        k === "d" ||
        k === "r" ||
        k === "m" ||
        k === "enter" ||
        k.indexOf("arrow") === 0
      ) {
        e.preventDefault();
      }
      audio.init();
      const wasStarted = Weekend.started;
      if (
        code === "KeyW" ||
        code === "ArrowUp" ||
        code === "Enter" ||
        k === "w" ||
        k === "arrowup" ||
        k === "enter"
      ) {
        Weekend.start();
      }
      if (!e.repeat) {
        if (code === "KeyM" || k === "m") {
          audio.toggleMute();
        }
        if (
          code === "KeyR" ||
          k === "r" ||
          (wasStarted && (code === "Enter" || k === "enter"))
        ) {
          onReset();
        }
      }
      if (code) keys[code] = true;
      if (k) keys["k_" + k] = true;
    },
    { passive: false },
  );

  window.addEventListener(
    "keyup",
    function (e) {
      const code = e.code || "";
      const k = (e.key || "").toLowerCase();
      if (code) keys[code] = false;
      if (k) keys["k_" + k] = false;
      if (
        !e.ctrlKey &&
        !e.metaKey &&
        !e.altKey &&
        !Weekend.modalOpen &&
        !Weekend.replayOpen &&
        !isEditableTarget(e.target) &&
        !(
          isActivatableTarget(e.target) &&
          (code === "Enter" || code === "Space" || k === " " || k === "enter")
        ) &&
        (GAME_KEY_CODES[code] || k === " ")
      ) {
        e.preventDefault();
      }
    },
    { passive: false },
  );

  window.addEventListener("blur", function () {
    const ks = Object.keys(keys);
    for (let i = 0; i < ks.length; i++) keys[ks[i]] = false;
  });

  window.addEventListener("mousedown", function () {
    audio.init();
  });

  return {
    isThrottle: function () {
      return !!(keys.KeyW || keys.ArrowUp || keys.k_w || keys.k_arrowup);
    },
    isBrake: function () {
      return !!(keys.KeyS || keys.ArrowDown || keys.k_s || keys.k_arrowdown);
    },
    isLeft: function () {
      return !!(keys.KeyA || keys.ArrowLeft || keys.k_a || keys.k_arrowleft);
    },
    isRight: function () {
      return !!(keys.KeyD || keys.ArrowRight || keys.k_d || keys.k_arrowright);
    },
    isHandbrake: function () {
      return !!(keys.Space || keys["k_ "]);
    },
  };
}
