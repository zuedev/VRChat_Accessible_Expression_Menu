/**
 * @typedef {object} View Mirrors `View` in src-tauri/src/lib.rs.
 * @property {boolean} connected
 * @property {string | null} avatarId
 * @property {string | null} parameter
 * @property {boolean} available
 * @property {"on" | "off" | "unknown"} state
 * @property {boolean | null} sent
 * @property {boolean} keepFocus
 * @property {string | null} problem
 * @property {string[]} focusLog newest first
 * @property {string | null} focusLogPath
 */

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

/** @param {string} id */
const byId = (id) => /** @type {HTMLElement} */ (document.getElementById(id));

const turnOn = /** @type {HTMLButtonElement} */ (byId("on"));
const turnOff = /** @type {HTMLButtonElement} */ (byId("off"));
const nameInput = /** @type {HTMLInputElement} */ (byId("name"));

let keepFocus = false;

/**
 * Leaves unchanged text alone so screen readers don't repeat it.
 * @param {string} id
 * @param {string} text
 */
function setText(id, text) {
  const element = byId(id);
  if (element.textContent !== text) element.textContent = text;
}

/** @param {View} view */
function describeConnection(view) {
  if (!view.connected) return "Looking for VRChat. Check that OSC is turned on in its Action Menu.";
  return `Connected. Avatar: ${view.avatarId ?? "unknown"}`;
}

/** @param {View} view */
function describeToggle(view) {
  if (!view.parameter) return "No toggle chosen.";
  if (!view.connected) return `${view.parameter}: unknown`;
  if (!view.available) return `${view.parameter} is not on this avatar.`;
  if (view.sent !== null) return `${view.parameter}: sent “${view.sent ? "on" : "off"}”, waiting for VRChat`;
  return `${view.parameter}: ${view.state}`;
}

/** @param {View} view */
function render(view) {
  keepFocus = view.keepFocus;

  byId("problem").hidden = !view.problem;
  setText("problem", view.problem ?? "");
  setText("connection", describeConnection(view));
  setText("toggle-state", describeToggle(view));
  turnOn.disabled = turnOff.disabled = !(view.connected && view.available);

  setText("mode", view.keepFocus ? "Now: keeping focus in VRChat." : "Now: normal window.");
  setText("keep-focus", view.keepFocus ? "Return to normal window" : "Keep focus in VRChat");

  setText("log-path", view.focusLogPath ? `Saved to ${view.focusLogPath}` : "");
  byId("log").replaceChildren(
    ...view.focusLog.map((line) => {
      const item = document.createElement("li");
      item.textContent = line;
      return item;
    }),
  );
}

/**
 * @param {string} command
 * @param {Record<string, unknown>} args
 */
async function run(command, args) {
  setText("error", "");
  try {
    await invoke(command, args);
  } catch (error) {
    setText("error", String(error));
  }
}

byId("choose").addEventListener("submit", (event) => {
  event.preventDefault();
  run("select_parameter", { name: nameInput.value });
});
turnOn.addEventListener("click", () => run("set_toggle", { on: true }));
turnOff.addEventListener("click", () => run("set_toggle", { on: false }));
byId("keep-focus").addEventListener("click", () => run("set_keep_focus", { enabled: !keepFocus }));

await listen("state", (event) => render(/** @type {View} */ (event.payload)));
render(await invoke("get_state"));
