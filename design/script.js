const codeSamples = {
  "analysis.jl": `<span class="keyword">using</span> CSV, DataFrames, Statistics

<span class="keyword">function</span> <span class="function">load_observations</span>(path)
    df = CSV.read(path, DataFrame)
    <span class="keyword">return</span> Matrix(df)
<span class="keyword">end</span>

<span class="keyword">function</span> <span class="function">fit_model</span>(spectrum)
    x = <span class="number">1</span>:length(spectrum)
    slope = cov(x, spectrum) / var(x)
    intercept = mean(spectrum) - slope * mean(x)
    r_squared = <span class="number">1</span> - sum((spectrum - (intercept .+ slope .* x)).^<span class="number">2</span>) /
        sum((spectrum .- mean(spectrum)).^<span class="number">2</span>)
    <span class="keyword">return</span> (; slope, intercept, r_squared)
<span class="keyword">end</span>

observations = load_observations(<span class="string">"data/observations.csv"</span>)
spectrum = mean(observations, dims=<span class="number">2</span>)[:, <span class="number">1</span>]
fit = fit_model(spectrum)

<span class="comment"># Inspect the fitted response</span>
println(<span class="string">"R² = "</span>, round(fit.r_squared, digits=<span class="number">4</span>))`,
  "model.jl": `<span class="keyword">module</span> AuroraModel

<span class="keyword">export</span> LinearResponse

<span class="keyword">struct</span> <span class="type">LinearResponse</span>
    slope::<span class="type">Float64</span>
    intercept::<span class="type">Float64</span>
<span class="keyword">end</span>

<span class="keyword">function</span> <span class="function">predict</span>(model::<span class="type">LinearResponse</span>, x)
    model.intercept .+ model.slope .* x
<span class="keyword">end</span>

<span class="keyword">end</span>`,
  "figures.jl": `<span class="keyword">using</span> Plots

plot(spectrum,
    label=<span class="string">"observed"</span>,
    linewidth=<span class="number">2</span>,
    xlabel=<span class="string">"Frequency"</span>,
    ylabel=<span class="string">"Intensity"</span>
)`,
  "Project.toml": `<span class="keyword">[deps]</span>
CSV = <span class="string">"336ed68f-0bac-5ca0-87d4-78b1e13-1f01"</span>
DataFrames = <span class="string">"a93c6f00-e57d-5684-b7b6-d8193f3e46c0"</span>
Plots = <span class="string">"91a5bcdd-55d7-5caf-9e0b-520d859cae80"</span>
Statistics = <span class="string">"10745b16-79ce-11e8-11f9-7d13ad32a3b2"</span>`,
  "observations.csv": `sample_id,frequency,control,treated
S-001,0.12,1.42,1.63
S-002,0.24,1.38,1.77
S-003,0.36,1.51,1.92
S-004,0.48,1.46,2.04`
};

const previews = {
  observations: 'observations =\n240×4 Matrix{Float64}',
  spectrum: 'spectrum =\n512-element Vector{Float64}',
  fit: 'fit = (\n  slope = 0.428,\n  intercept = 1.204,\n  r_squared = 0.983\n)',
  confidence: 'confidence = 0.983',
  labels: 'labels =\n[:baseline, :control,\n :treated, :unknown]'
};

const numericVariableSamples = {
  observations: {
    label: "Illustrative 4 × 4 sample from a 240 × 4 matrix",
    values: [
      [0.12, 1.42, 1.63, 1.48],
      [0.24, 1.38, 1.77, 1.58],
      [0.36, 1.51, 1.92, 1.72],
      [0.48, 1.46, 2.04, 1.75]
    ]
  },
  spectrum: {
    label: "Illustrative first 16 of 512 vector values",
    values: [
      [0.08, 0.10, 0.12, 0.15],
      [0.19, 0.23, 0.31, 0.42],
      [0.55, 0.70, 0.83, 0.95],
      [0.78, 0.64, 0.51, 0.36]
    ]
  }
};

const colorSchemeStops = {
  viridis: ["#440154", "#3b528b", "#21918c", "#5ec962", "#fde725"],
  cividis: ["#00204c", "#414d6b", "#7d7c78", "#b5a46c", "#ffe945"],
  inferno: ["#000004", "#57106e", "#bc3754", "#f98e09", "#fcffa4"],
  grayscale: ["#20242c", "#e6e8ef"]
};

const codeView = document.getElementById("codeView");
const gutter = document.getElementById("editorGutter");
let activeFile = "analysis.jl";
const editorDrafts = Object.create(null);
let activeMenuTrigger = null;

function ensureEditorTab(file) {
  const tabs = document.querySelector(".editor-tabs");
  if (tabs.querySelector(`[data-tab="${CSS.escape(file)}"]`)) return;
  const tab = document.createElement("button");
  tab.className = "editor-tab";
  tab.type = "button";
  tab.setAttribute("role", "tab");
  tab.setAttribute("aria-selected", "false");
  tab.dataset.tab = file;
  const icon = document.createElement("span");
  icon.className = "jl-glyph";
  icon.textContent = "JL";
  const label = document.createElement("span");
  label.textContent = file;
  const close = document.createElement("span");
  close.className = "tab-close";
  close.setAttribute("role", "button");
  close.setAttribute("aria-label", `Close ${file}`);
  close.tabIndex = 0;
  close.textContent = "×";
  tab.append(icon, label, close);
  tabs.append(tab);
}

function renderCode(file) {
  activeFile = file;
  ensureEditorTab(file);
  const savedDraft = editorDrafts[file];
  const saved = savedDraft !== undefined ? savedDraft : localStorage.getItem(`scires-file:${file}`);
  const sample = codeSamples[file] || `<span class="comment"># ${file}</span>\n\n<span class="keyword">begin</span>\n  <span class="comment">File preview is ready.</span>\n<span class="keyword">end</span>`;
  if (saved !== null && saved !== undefined) codeView.textContent = saved;
  else codeView.innerHTML = sample;
  const lines = sample.split("\n").length;
  gutter.innerHTML = Array.from({length: lines}, (_, i) => `<span class="${i === 11 ? "active" : ""}">${i + 1}</span>`).join("");
  document.getElementById("activeScript").textContent = file;
  document.querySelectorAll(".editor-tab").forEach(tab => {
    tab.classList.toggle("active", tab.dataset.tab === file);
    tab.setAttribute("aria-selected", tab.dataset.tab === file ? "true" : "false");
  });

  codeView.addEventListener("click", event => {
    const lineHeight = Number.parseFloat(getComputedStyle(codeView).lineHeight) || 21;
    const line = Math.max(1, Math.floor((event.clientY - codeView.getBoundingClientRect().top + codeView.scrollTop) / lineHeight) + 1);
    document.getElementById("cursorLine").textContent = String(line);
    gutter.querySelectorAll("span").forEach((number, index) => number.classList.toggle("active", index + 1 === line));
  });

  const restartConfirmToggle = document.getElementById("restartConfirmToggle");
  restartConfirmToggle.checked = localStorage.getItem("scires-confirm-restart") !== "off";
  restartConfirmToggle.addEventListener("change", event => {
    localStorage.setItem("scires-confirm-restart", event.target.checked ? "on" : "off");
  });

  document.querySelector(".config-select select").addEventListener("change", event => {
    showToast(`Julia executable set to ${event.target.value}`);
  });
  document.querySelectorAll(".file-tree .file").forEach(row => row.classList.toggle("selected", row.dataset.file === file));
}

renderCode("analysis.jl");

document.querySelectorAll(".file-tree .file").forEach(row => {
  row.addEventListener("click", () => renderCode(row.dataset.file));
});

document.querySelectorAll(".editor-tab").forEach(tab => {
  tab.addEventListener("click", event => {
    if (event.target.closest(".tab-close")) {
      event.stopPropagation();
      closeEditorTab(tab.dataset.tab);
      return;
    }
    renderCode(tab.dataset.tab);
  });
});

document.querySelector(".editor-tabs").addEventListener("click", event => {
  const tab = event.target.closest(".editor-tab");
  if (tab && !event.target.closest(".tab-close")) renderCode(tab.dataset.tab);
});

codeView.addEventListener("input", () => {
  editorDrafts[activeFile] = codeView.innerText;
  const activeTab = document.querySelector(`.editor-tab[data-tab="${CSS.escape(activeFile)}"]`);
  if (activeTab) activeTab.classList.add("dirty");
});

function saveCurrentFile() {
  if (!activeFile) {
    showToast("There is no open script to save");
    return;
  }
  editorDrafts[activeFile] = codeView.innerText;
  localStorage.setItem(`scires-file:${activeFile}`, codeView.innerText);
  const activeTab = document.querySelector(`.editor-tab[data-tab="${CSS.escape(activeFile)}"]`);
  if (activeTab) activeTab.classList.remove("dirty");
  showToast(`${activeFile} saved in this prototype`);
}

function closeEditorTab(file) {
  const tab = document.querySelector(`.editor-tab[data-tab="${CSS.escape(file)}"]`);
  if (!tab) return;
  if (tab.classList.contains("dirty") && !window.confirm(`Discard unsaved changes to ${file}?`)) return;
  const wasActive = file === activeFile;
  tab.remove();
  if (wasActive) {
    const next = document.querySelector(".editor-tab");
    if (next) renderCode(next.dataset.tab);
    else {
      codeView.innerHTML = '<span class="comment">No file open. Choose a script from the toolbar.</span>';
      activeFile = "";
      document.getElementById("activeScript").textContent = "No script selected";
    }
  }
}

document.querySelector(".editor-tabs").addEventListener("keydown", event => {
  if ((event.key === "Enter" || event.key === " ") && event.target.matches(".tab-close")) {
    event.preventDefault();
    event.stopPropagation();
    closeEditorTab(event.target.closest(".editor-tab").dataset.tab);
  }
});

document.querySelectorAll(".outline-items button").forEach(button => {
  button.addEventListener("click", () => {
    document.getElementById("cursorLine").textContent = button.dataset.line;
  });
});

const variableList = document.getElementById("variableList");
const sampleVariablesMarkup = variableList.innerHTML;
const variableFilter = document.getElementById("variableFilter");
const variableFilterEmpty = document.getElementById("variableFilterEmpty");
const variableColorScheme = document.getElementById("variableColorScheme");
const savedColorScheme = localStorage.getItem("scires-variable-colorscheme");
if (Object.prototype.hasOwnProperty.call(colorSchemeStops, savedColorScheme) || savedColorScheme === "none") {
  variableColorScheme.value = savedColorScheme;
}
let selectedVariable = "fit";

function interpolateColor(value, minimum, maximum, stops) {
  const fraction = minimum === maximum ? 0.5 : Math.max(0, Math.min(1, (value - minimum) / (maximum - minimum)));
  const scaled = fraction * (stops.length - 1);
  const start = Math.min(Math.floor(scaled), stops.length - 2);
  const amount = scaled - start;
  const channels = [1, 3, 5].map(index => {
    const first = Number.parseInt(stops[start].slice(index, index + 2), 16);
    const second = Number.parseInt(stops[start + 1].slice(index, index + 2), 16);
    return Math.round(first + (second - first) * amount);
  });
  return `rgb(${channels.join(", ")})`;
}

function contrastingTextColor(rgb) {
  const channels = rgb.match(/\d+/g).map(channel => Number(channel) / 255).map(channel =>
    channel <= 0.04045 ? channel / 12.92 : ((channel + 0.055) / 1.055) ** 2.4
  );
  const luminance = channels[0] * 0.2126 + channels[1] * 0.7152 + channels[2] * 0.0722;
  const whiteContrast = 1.05 / (luminance + 0.05);
  const darkContrast = (luminance + 0.05) / 0.05;
  return whiteContrast >= darkContrast ? "#ffffff" : "#111827";
}

function renderVariablePreview(name) {
  selectedVariable = name;
  const sample = numericVariableSamples[name];
  const previewContent = document.getElementById("previewContent");
  const dataPreview = document.getElementById("variableDataPreview");
  const colorSchemeTitle = document.getElementById("variablePreviewTitle");
  const legend = document.getElementById("heatmapLegend");
  const tableBody = document.querySelector("#heatmapTable tbody");

  colorSchemeTitle.textContent = sample ? "Sample preview" : "Preview";
  variableColorScheme.disabled = !sample;
  if (!sample) {
    dataPreview.hidden = true;
    previewContent.hidden = false;
    previewContent.textContent = previews[name] || "No sample variables in this session";
    return;
  }

  previewContent.hidden = true;
  dataPreview.hidden = false;
  document.getElementById("variableDataLabel").textContent = sample.label;
  document.getElementById("heatmapCaption").textContent = `${name} numeric sample values`;
  tableBody.replaceChildren();

  const values = sample.values.flat();
  const minimum = Math.min(...values);
  const maximum = Math.max(...values);
  const scheme = variableColorScheme.value;
  const stops = colorSchemeStops[scheme];
  document.getElementById("heatmapRamp").style.background = stops
    ? `linear-gradient(to right, ${stops.join(", ")})`
    : "var(--raised)";
  legend.hidden = scheme === "none";

  sample.values.forEach(row => {
    const tableRow = document.createElement("tr");
    row.forEach(value => {
      const cell = document.createElement("td");
      cell.textContent = value.toFixed(2);
      cell.setAttribute("aria-label", value.toString());
      cell.title = value.toString();
      if (stops) {
        const color = interpolateColor(value, minimum, maximum, stops);
        cell.style.backgroundColor = color;
        cell.style.color = contrastingTextColor(color);
      }
      tableRow.append(cell);
    });
    tableBody.append(tableRow);
  });
}

function filterVariables() {
  const query = variableFilter.value.trim().toLocaleLowerCase();
  const rows = [...variableList.querySelectorAll(".variable-row")];
  let visibleCount = 0;
  rows.forEach(row => {
    const matches = row.textContent.toLocaleLowerCase().includes(query);
    row.hidden = !matches;
    if (matches) visibleCount += 1;
  });
  variableFilterEmpty.hidden = !query || visibleCount > 0 || rows.length === 0;
}

variableFilter.addEventListener("input", filterVariables);

variableColorScheme.addEventListener("change", () => {
  localStorage.setItem("scires-variable-colorscheme", variableColorScheme.value);
  renderVariablePreview(selectedVariable);
});

variableList.addEventListener("click", event => {
  const row = event.target.closest(".variable-row");
  if (!row) return;
  document.querySelectorAll(".variable-row").forEach(item => item.classList.remove("selected"));
  row.classList.add("selected");
  renderVariablePreview(row.dataset.variable);
});

renderVariablePreview("fit");

document.querySelectorAll(".bottom-tab").forEach(tab => {
  tab.addEventListener("click", () => {
    document.querySelectorAll(".bottom-tab").forEach(item => {
      item.classList.toggle("active", item === tab);
      item.setAttribute("aria-selected", item === tab ? "true" : "false");
    });
    ["console","debugger","transfers"].forEach(name => {
      document.getElementById(`${name}Content`).classList.toggle("hidden", tab.dataset.bottomTab !== name);
    });
  });
});

document.querySelectorAll(".tree-row.folder").forEach(folder => {
  folder.addEventListener("click", () => {
    const name = folder.dataset.folder || folder.querySelector("span:last-child").textContent;
    folder.classList.toggle("open");
    const expanded = folder.classList.contains("open");
    folder.setAttribute("aria-expanded", expanded ? "true" : "false");
    document.querySelectorAll(`[data-parent="${CSS.escape(name)}"]`).forEach(child => {
      child.hidden = !expanded;
    });
  });
});

document.querySelector(".outline-toggle").addEventListener("click", event => {
  const button = event.currentTarget;
  const expanded = button.getAttribute("aria-expanded") !== "true";
  button.setAttribute("aria-expanded", expanded ? "true" : "false");
  button.querySelector(".chevron").classList.toggle("down", expanded);
  document.querySelector(".outline-items").hidden = !expanded;
});

document.querySelector(".outline-items").addEventListener("click", event => {
  const target = event.target.closest("button");
  if (!target) return;
  document.getElementById("cursorLine").textContent = target.dataset.line;
  showToast(`Moved to line ${target.dataset.line}`);
});

const kernelStatus = document.getElementById("kernelStatus");
const kernelStatusText = document.getElementById("kernelStatusText");
const runButton = document.getElementById("runButton");
const interruptButton = document.getElementById("interruptButton");
const restartButton = document.getElementById("restartButton");
let runningTimer;

function setKernelState(state) {
  kernelStatus.className = `kernel-status ${state}`;
  const variableKernel = document.querySelector(".kernel-filter");
  variableKernel.classList.toggle("running", state === "running" || state === "restarting");
  variableKernel.classList.toggle("stopped", state === "stopped");
  if (state === "ready") kernelStatusText.textContent = "Kernel ready";
  if (state === "running") kernelStatusText.textContent = "Running";
  if (state === "restarting") kernelStatusText.textContent = "Restarting";
  if (state === "stopped") kernelStatusText.textContent = "Kernel stopped";
  interruptButton.disabled = state !== "running";
  runButton.disabled = state !== "ready";
  runButton.querySelector("span").textContent = state === "running" ? "Running" : "Run";
}

function runCode(mode) {
  if (!activeFile) {
    showToast("Select a script before running");
    return;
  }
  const fileAtRun = activeFile;
  if (kernelStatus.classList.contains("stopped")) setKernelState("ready");
  if (runButton.disabled) return;
  let command = `include("src/${fileAtRun}")`;
  if (mode === "selection") {
    const selection = window.getSelection()?.toString().trim();
    if (!selection) {
      showToast("Select code in the editor first");
      return;
    }
    command = selection;
  } else if (mode === "line") {
    const lineNumber = Number(document.getElementById("cursorLine").textContent);
    command = codeView.innerText.split("\n")[lineNumber - 1]?.trim() || "";
    if (!command) {
      showToast("The current line is empty");
      return;
    }
  }
  setKernelState("running");
  const consoleOutput = document.getElementById("consoleOutput");
  document.querySelector('[data-bottom-tab="console"]').click();
  consoleOutput.innerHTML += `\n<span class="prompt">julia&gt;</span> ${escapeHtml(command)}`;
  runningTimer = window.setTimeout(() => {
    const output = fileAtRun === "analysis.jl" && mode === "file" ? "R² = 0.9830" : `${fileAtRun} completed`;
    consoleOutput.innerHTML += `\n<span class="success">✓</span> ${escapeHtml(output)}\n<span class="prompt">julia&gt;</span> <span class="cursor"></span>`;
    setKernelState("ready");
    showToast(`${fileAtRun} completed`);
  }, 900);
}

runButton.addEventListener("click", () => runCode("file"));

interruptButton.addEventListener("click", () => {
  clearTimeout(runningTimer);
  setKernelState("ready");
  document.getElementById("consoleOutput").innerHTML += `\n<span class="warning">Interrupt received</span>\n<span class="prompt">julia&gt;</span> <span class="cursor"></span>`;
  showToast("Kernel interrupted");
});

restartButton.addEventListener("click", () => {
  restartKernel();
});

document.addEventListener("keydown", event => {
  if (event.ctrlKey && event.key === "Enter") {
    event.preventDefault();
    runCode("file");
  }
  if (event.ctrlKey && event.key.toLowerCase() === "s") {
    event.preventDefault();
    saveCurrentFile();
  }
  if (event.ctrlKey && event.key.toLowerCase() === "n") {
    event.preventDefault();
    openNewScriptDialog();
  }
  if (event.ctrlKey && event.key.toLowerCase() === "o") {
    event.preventDefault();
    openScriptMenu();
  }
  if (event.ctrlKey && event.key.toLowerCase() === "w") {
    event.preventDefault();
    closeEditorTab(activeFile);
  }
});

function restartKernel() {
  if (document.getElementById("restartConfirmToggle").checked && !window.confirm("Restart the Julia kernel? In-memory variables will be cleared.")) return;
  clearTimeout(runningTimer);
  setKernelState("restarting");
  window.setTimeout(() => {
    setKernelState("ready");
    showToast("Julia kernel restarted");
  }, 700);
}

document.getElementById("clearConsole").addEventListener("click", () => {
  document.getElementById("consoleOutput").innerHTML = '<span class="prompt">julia&gt;</span> <span class="cursor"></span>';
  showToast("Console cleared");
});

document.getElementById("collapseConsole").addEventListener("click", event => {
  const workspace = document.querySelector(".workspace");
  const collapsed = !workspace.classList.contains("hide-console");
  workspace.classList.toggle("hide-console", collapsed);
  event.currentTarget.setAttribute("aria-expanded", collapsed ? "false" : "true");
  event.currentTarget.setAttribute("aria-label", collapsed ? "Expand console" : "Collapse console");
  showToast(collapsed ? "Console collapsed" : "Console expanded");
});

const themeButton = document.getElementById("themeButton");
const themeOptions = document.querySelectorAll("[data-theme-option]");
const themeIcon = document.getElementById("themeIcon");

function setTheme(theme, announce = true) {
  const light = theme === "light";
  document.body.classList.toggle("light-theme", light);
  if (light) {
    themeIcon.innerHTML = '<path d="M16.5 12.2A7 7 0 0 1 7.8 3.5a7 7 0 1 0 8.7 8.7Z"/>';
    themeButton.title = "Switch to dark theme";
    themeButton.setAttribute("aria-label", "Switch to dark theme");
  } else {
    themeIcon.innerHTML = '<circle cx="10" cy="10" r="3"/><path d="M10 2v2M10 16v2M2 10h2M16 10h2M4.3 4.3l1.4 1.4M14.3 14.3l1.4 1.4M15.7 4.3l-1.4 1.4M5.7 14.3l-1.4 1.4"/>';
    themeButton.title = "Switch to light theme";
    themeButton.setAttribute("aria-label", "Switch to light theme");
  }
  themeOptions.forEach(option => {
    const selected = option.dataset.themeOption === theme;
    option.setAttribute("aria-checked", selected ? "true" : "false");
  });
  localStorage.setItem("scires-theme", theme);
  if (announce) showToast(light ? "Light theme" : "Dark theme");
}

themeButton.addEventListener("click", () => {
  setTheme(document.body.classList.contains("light-theme") ? "dark" : "light");
});

themeOptions.forEach(option => {
  option.addEventListener("click", () => setTheme(option.dataset.themeOption));
});

const savedTheme = localStorage.getItem("scires-theme");
setTheme(savedTheme || "dark", false);

document.getElementById("layoutButton").addEventListener("click", () => {
  executeCommand("reset-layout");
});

const scriptPicker = document.getElementById("scriptPicker");
const scriptMenu = document.getElementById("scriptMenu");
const configButton = document.getElementById("configButton");
const configMenu = document.getElementById("configMenu");
const commandMenu = document.getElementById("commandMenu");
const workspace = document.querySelector(".workspace");
const plotsSection = document.querySelector(".plots-section");
const samplePlotsMarkup = plotsSection.innerHTML;
const menuTriggers = document.querySelectorAll(".menu-trigger");
const appMenus = {
  File: [
    {label:"New Julia script", command:"new-script", shortcut:"Ctrl+N"},
    {label:"Open script…", command:"open-script", shortcut:"Ctrl+O"},
    {label:"Save script", command:"save", shortcut:"Ctrl+S"},
    {label:"Save all", command:"save-all"},
    {separator:true},
    {label:"Close current tab", command:"close-tab", shortcut:"Ctrl+W"}
  ],
  Edit: [
    {label:"Undo", command:"undo", shortcut:"Ctrl+Z"},
    {label:"Redo", command:"redo", shortcut:"Ctrl+Y"},
    {separator:true},
    {label:"Cut", command:"cut", shortcut:"Ctrl+X"},
    {label:"Copy", command:"copy", shortcut:"Ctrl+C"},
    {label:"Select all", command:"select-all", shortcut:"Ctrl+A"}
  ],
  View: [
    {label:"Toggle Explorer", command:"toggle-explorer"},
    {label:"Toggle Variables and Plots", command:"toggle-data"},
    {label:"Toggle Console", command:"toggle-console"},
    {separator:true},
    {label:"Switch theme", command:"toggle-theme"},
    {label:"Reset workbench layout", command:"reset-layout"}
  ],
  Run: [
    {label:"Run current script", command:"run-file", shortcut:"Ctrl+Enter"},
    {label:"Run selection", command:"run-selection"},
    {label:"Run current line", command:"run-line"},
    {separator:true},
    {label:"Interrupt execution", command:"interrupt"}
  ],
  Kernel: [
    {label:"Start Julia kernel", command:"kernel-start"},
    {label:"Stop Julia kernel", command:"kernel-stop"},
    {label:"Restart Julia kernel…", command:"kernel-restart"},
    {separator:true},
    {label:"Clear sample variables", command:"clear-variables"}
  ],
  Environment: [
    {label:"Select runtime…", command:"select-environment"},
    {label:"Manage packages", command:"manage-packages"},
    {label:"Environment details", command:"environment-details"}
  ],
  Help: [
    {label:"Keyboard shortcuts", command:"shortcuts"},
    {label:"Documentation", command:"documentation"},
    {separator:true},
    {label:"About SciRes", command:"about"}
  ]
};

function closeMenus(except = null) {
  [scriptMenu, configMenu, commandMenu].forEach(menu => {
    if (menu !== except) menu.classList.remove("open");
  });
  scriptPicker.setAttribute("aria-expanded", scriptMenu === except && scriptMenu.classList.contains("open") ? "true" : "false");
  configButton.setAttribute("aria-expanded", configMenu === except && configMenu.classList.contains("open") ? "true" : "false");
  menuTriggers.forEach(trigger => trigger.setAttribute("aria-expanded", "false"));
  document.getElementById("compactMenuButton").setAttribute("aria-expanded", "false");
  document.querySelectorAll("[data-context-menu], #projectPicker, #environmentPicker").forEach(trigger => trigger.setAttribute("aria-expanded", "false"));
}

function positionPopup(menu, trigger, minWidth = 230) {
  const rect = trigger.getBoundingClientRect();
  const width = Math.max(menu.offsetWidth || minWidth, minWidth);
  menu.style.left = `${Math.max(8, Math.min(rect.left, window.innerWidth - width - 8))}px`;
  menu.style.top = `${Math.max(8, Math.min(rect.bottom + 4, window.innerHeight - Math.min(menu.offsetHeight || 330, window.innerHeight - 16) - 8))}px`;
}

function openCommandMenu(trigger, title, items) {
  closeMenus(commandMenu);
  activeMenuTrigger = trigger;
  commandMenu.replaceChildren();
  const heading = document.createElement("div");
  heading.className = "command-menu-title";
  heading.textContent = title;
  commandMenu.append(heading);
  items.forEach(item => {
    if (item.separator) {
      const separator = document.createElement("div");
      separator.className = "command-menu-separator";
      separator.setAttribute("role", "separator");
      commandMenu.append(separator);
      return;
    }
    const button = document.createElement("button");
    button.className = "command-menu-item";
    button.type = "button";
    button.setAttribute("role", "menuitem");
    button.dataset.command = item.command;
    const label = document.createElement("span");
    label.textContent = item.label;
    button.append(label);
    if (item.shortcut) {
      const shortcut = document.createElement("kbd");
      shortcut.textContent = item.shortcut;
      button.append(shortcut);
    }
    commandMenu.append(button);
  });
  positionPopup(commandMenu, trigger);
  commandMenu.classList.add("open");
  commandMenu.setAttribute("aria-label", title);
  trigger.setAttribute("aria-expanded", "true");
  const firstItem = commandMenu.querySelector('[role="menuitem"]');
  if (firstItem) firstItem.focus();
}

function openScriptMenu() {
  closeMenus(scriptMenu);
  activeMenuTrigger = scriptPicker;
  positionPopup(scriptMenu, scriptPicker);
  scriptMenu.classList.add("open");
  scriptPicker.setAttribute("aria-expanded", "true");
}

menuTriggers.forEach(trigger => {
  trigger.addEventListener("click", event => {
    event.stopPropagation();
    const name = trigger.dataset.appMenu;
    if (commandMenu.classList.contains("open") && commandMenu.getAttribute("aria-label") === `${name} menu`) {
      closeMenus();
      return;
    }
    openCommandMenu(trigger, `${name} menu`, appMenus[name]);
  });
});

const compactMenuButton = document.getElementById("compactMenuButton");
compactMenuButton.addEventListener("click", event => {
  event.stopPropagation();
  const items = Object.keys(appMenus).map(name => ({label:name, command:`open-app-menu:${name}`}));
  openCommandMenu(compactMenuButton, "Application menu", items);
  compactMenuButton.setAttribute("aria-expanded", "true");
});

scriptPicker.addEventListener("click", event => {
  event.stopPropagation();
  if (scriptMenu.classList.contains("open")) closeMenus();
  else openScriptMenu();
});

configButton.addEventListener("click", event => {
  event.stopPropagation();
  const opening = !configMenu.classList.contains("open");
  closeMenus(opening ? configMenu : null);
  configMenu.classList.toggle("open", opening);
  configButton.setAttribute("aria-expanded", opening ? "true" : "false");
  if (opening) positionPopup(configMenu, configButton, 306);
});

document.getElementById("closeConfig").addEventListener("click", () => closeMenus(null));

document.addEventListener("click", event => {
  if (!scriptMenu.contains(event.target) && !configMenu.contains(event.target) && !commandMenu.contains(event.target) &&
      !event.target.closest(".menu-trigger, #scriptPicker, #configButton, [data-context-menu], #projectPicker, #environmentPicker")) closeMenus(null);
});

document.getElementById("lineNumbersToggle").addEventListener("change", event => {
  gutter.style.display = event.target.checked ? "block" : "none";
  document.getElementById("editor").classList.toggle("without-gutter", !event.target.checked);
  localStorage.setItem("scires-line-numbers", event.target.checked ? "on" : "off");
});

document.getElementById("wrapEditorToggle").addEventListener("change", event => {
  codeView.classList.toggle("wrapped", event.target.checked);
  localStorage.setItem("scires-wrap-lines", event.target.checked ? "on" : "off");
});

const lineNumbersToggle = document.getElementById("lineNumbersToggle");
const wrapEditorToggle = document.getElementById("wrapEditorToggle");
lineNumbersToggle.checked = localStorage.getItem("scires-line-numbers") !== "off";
gutter.style.display = lineNumbersToggle.checked ? "block" : "none";
document.getElementById("editor").classList.toggle("without-gutter", !lineNumbersToggle.checked);
wrapEditorToggle.checked = localStorage.getItem("scires-wrap-lines") === "on";
codeView.classList.toggle("wrapped", wrapEditorToggle.checked);

function openContextMenu(trigger, title, items) {
  openCommandMenu(trigger, title, items);
}

document.querySelectorAll("[data-context-menu]").forEach(trigger => {
  trigger.addEventListener("click", event => {
    event.stopPropagation();
    const type = trigger.dataset.contextMenu;
    const items = {
      explorer: [
        {label:"New Julia script", command:"new-script"},
        {label:"New folder", command:"new-folder"},
        {separator:true},
        {label:"Collapse folders", command:"collapse-folders"},
        {label:"Refresh explorer", command:"refresh-explorer"}
      ],
      variables: [
        {label:"Refresh variables", command:"refresh-variables"},
        {label:"Copy selected variable name", command:"copy-variable"},
        {label:"Toggle preview", command:"toggle-preview"},
        {separator:true},
        {label:"Clear sample variables", command:"clear-variables"}
      ],
      plots: [
        {label:"Open plot preview", command:"open-plot"},
        {label:"Export as SVG", command:"export-plot"},
        {label:"Clear plots", command:"clear-plots"},
        {label:"Restore sample plot", command:"restore-plots"}
      ]
    }[type];
    openContextMenu(trigger, `${type[0].toUpperCase()}${type.slice(1)} actions`, items);
  });
});

document.getElementById("projectPicker").addEventListener("click", event => {
  event.stopPropagation();
  const trigger = event.currentTarget;
  openCommandMenu(trigger, "Recent projects", [
    {label:"aurora-analysis", command:"project:aurora-analysis"},
    {label:"climate-study", command:"project:climate-study"},
    {label:"kinetics-model", command:"project:kinetics-model"},
    {separator:true},
    {label:"Open project…", command:"open-project"}
  ]);
});

document.getElementById("environmentPicker").addEventListener("click", event => {
  event.stopPropagation();
  openEnvironmentMenu(event.currentTarget);
});

function openEnvironmentMenu(trigger) {
  openCommandMenu(trigger, "Available runtimes", [
    {label:"Julia 1.10.4 · active", command:"environment:Julia 1.10.4"},
    {label:"Julia 1.11.3", command:"environment:Julia 1.11.3"},
    {label:"Julia 1.9.4", command:"environment:Julia 1.9.4"},
    {separator:true},
    {label:"Python 3.12", command:"environment:Python 3.12"},
    {label:"R 4.4", command:"environment:R 4.4"},
    {separator:true},
    {label:"Manage environments…", command:"environment-details"}
  ]);
}

document.getElementById("commandMenu").addEventListener("click", event => {
  const item = event.target.closest("[data-command]");
  if (!item) return;
  const command = item.dataset.command;
  closeMenus();
  executeCommand(command);
});

function openNewScriptDialog() {
  closeMenus();
  const dialog = document.getElementById("newScriptDialog");
  if (!dialog.open) dialog.showModal();
  document.getElementById("newScriptName").focus();
  document.getElementById("newScriptName").select();
}

function escapeHtml(value) {
  return value.replace(/[&<>"']/g, char => ({
    "&":"&amp;", "<":"&lt;", ">":"&gt;", '"':"&quot;", "'":"&#39;"
  }[char]));
}

function createScript(name) {
  const safeName = name.trim();
  if (!/^[\w.-]+\.jl$/i.test(safeName)) {
    showToast("Use a valid script name ending in .jl");
    return false;
  }
  if (codeSamples[safeName] || document.querySelector(`[data-file="${CSS.escape(safeName)}"]`)) {
    showToast("A script with that name already exists");
    return false;
  }
  codeSamples[safeName] = `<span class="comment"># ${escapeHtml(safeName)}</span>\n\n<span class="keyword">function</span> <span class="function">main</span>()\n    <span class="comment"># Add your analysis here</span>\n<span class="keyword">end</span>`;
  const row = document.createElement("li");
  row.className = "tree-row file level-one";
  row.dataset.parent = "src";
  row.dataset.file = safeName;
  const sourceFolder = document.querySelector('[data-folder="src"]');
  sourceFolder.classList.add("open");
  sourceFolder.setAttribute("aria-expanded", "true");
  row.hidden = false;
  row.innerHTML = '<span class="jl-glyph">JL</span>';
  const label = document.createElement("span");
  label.textContent = safeName;
  row.append(label);
  row.addEventListener("click", () => renderCode(safeName));
  document.getElementById("fileTree").insertBefore(row, document.querySelector('[data-file="Project.toml"]'));
  const menuItem = document.createElement("button");
  menuItem.type = "button";
  menuItem.setAttribute("role", "menuitem");
  menuItem.dataset.script = safeName;
  menuItem.innerHTML = '<span class="jl-glyph">JL</span>';
  const menuLabel = document.createElement("span");
  menuLabel.innerHTML = `<strong>${escapeHtml(safeName)}</strong><small>New script</small>`;
  menuItem.append(menuLabel);
  scriptMenu.append(menuItem);
  renderCode(safeName);
  return true;
}

document.getElementById("createScriptButton").addEventListener("click", event => {
  event.preventDefault();
  if (createScript(document.getElementById("newScriptName").value)) {
    document.getElementById("newScriptDialog").close();
    showToast(`${activeFile} created in the prototype`);
  }
});

document.querySelector(".script-menu").addEventListener("click", event => {
  const item = event.target.closest("[data-script]");
  if (!item) return;
  renderCode(item.dataset.script);
  closeMenus();
});

function executeCommand(command) {
  if (command.startsWith("project:")) {
    const name = command.slice("project:".length);
    document.querySelector(".project-picker > span:not(.folder-icon)").textContent = name;
    showToast(`Project switched to ${name}`);
    return;
  }
  if (command.startsWith("environment:")) {
    const name = command.slice("environment:".length);
    document.querySelector(".environment-picker > span:not(.julia-glyph)").textContent = name;
    document.querySelector(".kernel-filter span:nth-child(2)").textContent = name;
    showToast(`Runtime set to ${name}`);
    return;
  }
  switch (command) {
    case "new-script": openNewScriptDialog(); break;
    case "open-script": openScriptMenu(); break;
    case "save": saveCurrentFile(); break;
    case "save-all":
      if (activeFile) editorDrafts[activeFile] = codeView.innerText;
      document.querySelectorAll(".editor-tab").forEach(tab => {
        const file = tab.dataset.tab;
        const value = editorDrafts[file];
        if (value !== undefined) localStorage.setItem(`scires-file:${file}`, value);
        tab.classList.remove("dirty");
      });
      showToast("Open scripts saved in this prototype");
      break;
    case "close-tab": closeEditorTab(activeFile); break;
    case "undo": document.execCommand("undo"); break;
    case "redo": document.execCommand("redo"); break;
    case "cut": document.execCommand("cut"); break;
    case "copy": document.execCommand("copy"); break;
    case "select-all": codeView.focus(); document.execCommand("selectAll"); break;
    case "toggle-explorer": workspace.classList.toggle("hide-explorer"); break;
    case "toggle-data": workspace.classList.toggle("hide-data"); break;
    case "toggle-console": document.getElementById("collapseConsole").click(); break;
    case "toggle-theme": themeButton.click(); break;
    case "reset-layout":
      workspace.classList.remove("hide-explorer", "hide-data", "hide-console");
      document.getElementById("collapseConsole").setAttribute("aria-expanded", "true");
      document.querySelector('[data-bottom-tab="console"]').click();
      renderCode("analysis.jl");
      showToast("Workbench layout reset");
      break;
    case "run-file": runCode("file"); break;
    case "run-selection": runCode("selection"); break;
    case "run-line": runCode("line"); break;
    case "interrupt": interruptButton.click(); break;
    case "kernel-start": setKernelState("ready"); showToast("Julia kernel started"); break;
    case "kernel-stop":
      clearTimeout(runningTimer);
      setKernelState("stopped");
      showToast("Julia kernel stopped");
      break;
    case "kernel-restart": restartKernel(); break;
    case "clear-variables": clearVariables(); break;
    case "select-environment": openEnvironmentMenu(document.getElementById("environmentPicker")); break;
    case "manage-packages": showToast("Package management is not connected in this prototype"); break;
    case "environment-details": showToast("Environment details are illustrative in this prototype"); break;
    case "new-folder": openNewFolderDialog(); break;
    case "collapse-folders":
      document.querySelectorAll(".tree-row.folder").forEach(folder => {
        folder.classList.remove("open");
        document.querySelectorAll(`[data-parent="${CSS.escape(folder.dataset.folder || folder.querySelector("span:last-child").textContent)}"]`).forEach(child => { child.hidden = true; });
      });
      break;
    case "refresh-explorer": showToast("Explorer refreshed"); break;
    case "refresh-variables": refreshVariables(); break;
    case "copy-variable": copySelectedVariable(); break;
    case "toggle-preview": document.getElementById("variablePreview").hidden = !document.getElementById("variablePreview").hidden; break;
    case "open-plot":
      if (!plotsSection.querySelector(".plot")) showToast("There is no plot to preview");
      else document.getElementById("plotDialog").showModal();
      break;
    case "export-plot": exportPlot(); break;
    case "clear-plots": clearPlots(); break;
    case "restore-plots": restorePlots(); break;
    case "shortcuts": document.getElementById("shortcutsDialog").showModal(); break;
    case "documentation": showToast("Documentation link is not configured in this prototype"); break;
    case "about": document.getElementById("aboutDialog").showModal(); break;
    case "open-project": showToast("Project opening is not connected in this prototype"); break;
    case "open-app-menu:File": openCommandMenu(document.getElementById("compactMenuButton"), "File menu", appMenus.File); break;
    case "open-app-menu:Edit": openCommandMenu(document.getElementById("compactMenuButton"), "Edit menu", appMenus.Edit); break;
    case "open-app-menu:View": openCommandMenu(document.getElementById("compactMenuButton"), "View menu", appMenus.View); break;
    case "open-app-menu:Run": openCommandMenu(document.getElementById("compactMenuButton"), "Run menu", appMenus.Run); break;
    case "open-app-menu:Kernel": openCommandMenu(document.getElementById("compactMenuButton"), "Kernel menu", appMenus.Kernel); break;
    case "open-app-menu:Environment": openCommandMenu(document.getElementById("compactMenuButton"), "Environment menu", appMenus.Environment); break;
    case "open-app-menu:Help": openCommandMenu(document.getElementById("compactMenuButton"), "Help menu", appMenus.Help); break;
    default: showToast("This action is not available in the prototype");
  }
}

function createFolder() {
  const name = document.getElementById("newFolderName").value.trim();
  if (!name || !/^[\w.-]+$/.test(name)) {
    showToast("Use letters, numbers, dots, dashes, or underscores");
    return false;
  }
  if (document.querySelector(`[data-folder="${CSS.escape(name)}"]`)) {
    showToast("That folder already exists");
    return false;
  }
  const folder = document.createElement("li");
  folder.className = "tree-row folder";
  folder.dataset.folder = name;
  folder.innerHTML = '<span class="chevron"></span><span class="folder-glyph"></span>';
  const label = document.createElement("span");
  label.textContent = name;
  folder.append(label);
  folder.addEventListener("click", () => {
    folder.classList.toggle("open");
    folder.setAttribute("aria-expanded", folder.classList.contains("open") ? "true" : "false");
  });
  document.getElementById("fileTree").append(folder);
  return true;
}

function openNewFolderDialog() {
  const dialog = document.getElementById("newFolderDialog");
  if (!dialog.open) dialog.showModal();
  document.getElementById("newFolderName").focus();
  document.getElementById("newFolderName").select();
}

document.getElementById("createFolderButton").addEventListener("click", event => {
  event.preventDefault();
  const name = document.getElementById("newFolderName").value.trim();
  if (createFolder()) {
    document.getElementById("newFolderDialog").close();
    showToast(`${name} folder added to the prototype`);
  }
});

function copySelectedVariable() {
  const selected = document.querySelector(".variable-row.selected .variable-name");
  if (!selected) {
    showToast("Select a variable first");
    return;
  }
  if (!navigator.clipboard) {
    showToast("Clipboard access is unavailable");
    return;
  }
  navigator.clipboard.writeText(selected.textContent).then(
    () => showToast(`${selected.textContent} copied`),
    () => showToast("Clipboard access is unavailable")
  );
}

function exportPlot() {
  const svg = plotsSection.querySelector(".plot");
  if (!svg) {
    showToast("There is no plot to export");
    return;
  }
  const blob = new Blob([svg.outerHTML], {type:"image/svg+xml"});
  const url = URL.createObjectURL(blob);
  const link = document.createElement("a");
  link.href = url;
  link.download = "frequency-spectrum.svg";
  link.click();
  URL.revokeObjectURL(url);
  showToast("Plot exported as SVG");
}

function clearPlots() {
  plotsSection.querySelector(".plot-card")?.remove();
  if (!plotsSection.querySelector(".empty-state")) {
    const empty = document.createElement("div");
    empty.className = "empty-state";
    empty.innerHTML = "<strong>No plots in this session</strong><span>Run a script that creates a plot.</span>";
    plotsSection.append(empty);
  }
  plotsSection.querySelector(".count-badge").textContent = "0";
}

function restorePlots() {
  plotsSection.innerHTML = samplePlotsMarkup;
  showToast("Sample plots restored");
}

function clearVariables() {
  variableList.replaceChildren();
  document.querySelector(".right-panel-heading .variable-count").textContent = "0";
  renderVariablePreview(null);
  showToast("Sample variables cleared");
}

function refreshVariables() {
  variableList.innerHTML = sampleVariablesMarkup;
  filterVariables();
  document.querySelector(".right-panel-heading .variable-count").textContent = "5";
  renderVariablePreview("fit");
  showToast("Sample variables restored");
}

plotsSection.addEventListener("click", event => {
  if (event.target.closest(".plot-open")) executeCommand("open-plot");
});
document.getElementById("exportPlotButton").addEventListener("click", event => {
  event.preventDefault();
  exportPlot();
});

document.addEventListener("keydown", event => {
  if (event.key === "Escape") {
    const trigger = activeMenuTrigger;
    closeMenus();
    trigger?.focus();
    return;
  }
  if (event.key === "ArrowDown" && commandMenu.classList.contains("open")) {
    event.preventDefault();
    const items = [...commandMenu.querySelectorAll('[role="menuitem"]')];
    const index = items.indexOf(document.activeElement);
    items[(index + 1) % items.length]?.focus();
  }
  if (event.key === "ArrowUp" && commandMenu.classList.contains("open")) {
    event.preventDefault();
    const items = [...commandMenu.querySelectorAll('[role="menuitem"]')];
    const index = items.indexOf(document.activeElement);
    items[(index - 1 + items.length) % items.length]?.focus();
  }
});

const transferDialog = document.getElementById("transferDialog");
const variableDetails = {
  observations: {type:"Matrix{Float64}", size:"7.5 KB"},
  spectrum: {type:"Vector{Float64}", size:"4 KB"},
  fit: {type:"NamedTuple", size:"96 bytes"},
  confidence: {type:"Float64", size:"8 bytes"},
  labels: {type:"Vector{Symbol}", size:"48 bytes"}
};

document.getElementById("sendButton").addEventListener("click", () => {
  const selected = document.querySelector(".variable-row.selected");
  if (!selected) {
    showToast("Select a variable to transfer");
    return;
  }
  const name = selected.dataset.variable;
  const meta = variableDetails[name] || {type:"Value", size:"unknown"};
  document.querySelector("#transferDialog h2").textContent = `Send ${name} to Python`;
  document.getElementById("transferSourceName").textContent = name;
  document.getElementById("transferType").textContent = meta.type;
  document.getElementById("transferSize").textContent = meta.size;
  document.getElementById("destinationInput").value = name;
  document.getElementById("destinationName").textContent = name;
  transferDialog.dataset.variable = name;
  transferDialog.showModal();
});
document.getElementById("destinationInput").addEventListener("input", event => {
  document.getElementById("destinationName").textContent = event.target.value || "fit";
});
document.getElementById("confirmTransfer").addEventListener("click", event => {
  event.preventDefault();
  const name = transferDialog.dataset.variable || "value";
  const destination = document.getElementById("destinationInput").value.trim();
  if (!destination) {
    showToast("Enter a destination variable name");
    return;
  }
  const row = document.createElement("div");
  row.className = "transfer-row";
  const status = document.createElement("span");
  status.className = "status-dot";
  const details = document.createElement("div");
  const title = document.createElement("strong");
  title.textContent = `${name} → ${destination}`;
  const state = document.createElement("span");
  state.textContent = "Julia → Python · simulated transfer";
  details.append(title, state);
  const time = document.createElement("time");
  time.textContent = new Date().toLocaleTimeString([], {hour:"2-digit", minute:"2-digit"});
  row.append(status, details, time);
  document.getElementById("transfersContent").prepend(row);
  transferDialog.close();
  showToast(`${name} transfer simulated`);
});

let toastTimer;
function showToast(message) {
  const toast = document.getElementById("toast");
  toast.textContent = message;
  toast.classList.add("visible");
  clearTimeout(toastTimer);
  toastTimer = window.setTimeout(() => toast.classList.remove("visible"), 2200);
}
