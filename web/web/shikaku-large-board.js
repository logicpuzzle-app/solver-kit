// Large Shikaku boards use batched SVG paths, with static clues and independently updated chunks.
const CELL = 40;
const DISPLAY_CELL = 20;
const CHUNK = 256;
const NEVER = Infinity;
const INK = "var(--shikaku-wall, #111)";
const WHITE = "var(--shikaku-white, #fff)";
const COLORS = ["var(--shikaku-owned, #eee)", "var(--hw-step-recent-fill, #f2f6fd)", "var(--hw-step-current-fill, #e3eeff)"];
const STROKES = [INK, "var(--hw-step-recent-stroke, #8aa0bb)", "var(--hw-step-current-stroke, #2456d6)"];

export function isLargeShikaku(raw) {
  return raw.kind === "shikaku" && Math.max(raw.cols, raw.rows) > 48 && Array.isArray(raw.clues) && Array.isArray(raw.walls);
}

export function largeShikakuBoard(raw, { doc = document } = {}) {
  const { cols, rows, numbers, clues, walls, steps = [] } = raw;
  const moves = steps ?? [];
  const n = cols * rows, w = cols * CELL, h = rows * CELL;
  const vertical = (cols - 1) * rows;
  const owner = new Int32Array(n).fill(-1);
  const cellTime = new Float64Array(n).fill(NEVER);
  const rectTime = new Float64Array(numbers.length);
  const edgeTime = new Float64Array(vertical + cols * (rows - 1)).fill(NEVER);
  const wall = new Uint8Array(edgeTime.length);
  const changed = moves.map(() => new Set());
  const dirtyCell = (set, cell) => {
    set.add(Math.floor(cell / CHUNK));
    if (cell % cols) set.add(Math.floor((cell - 1) / CHUNK));
    if (cell >= cols) set.add(Math.floor((cell - cols) / CHUNK));
  };
  const edgeCell = edge => edge < vertical
    ? Math.floor(edge / (cols - 1)) * cols + edge % (cols - 1)
    : edge - vertical;
  numbers.forEach((cell, id) => { owner[cell] = id; cellTime[cell] = 0; });
  for (const edge of walls) { wall[edge] = 1; edgeTime[edge] = 0; }
  moves.forEach((move, i) => {
    const at = i + 1, dirty = changed[i];
    for (const [cell, id] of move.cells) {
      owner[cell] = id; cellTime[cell] = at;
      dirtyCell(dirty, cell);
    }
    for (const id of move.rects) {
      rectTime[id] = at;
      const [x, y, width, height] = raw.rects[id];
      for (let row = y; row < y + height; row++) {
        const first = Math.floor((row * cols + x) / CHUNK);
        const last = Math.floor((row * cols + x + width - 1) / CHUNK);
        for (let chunk = first; chunk <= last; chunk++) dirty.add(chunk);
      }
    }
    for (const edge of move.wall) { edgeTime[edge] = at; dirtyCell(dirty, edgeCell(edge)); }
    for (const edge of move.open) { edgeTime[edge] = at; dirtyCell(dirty, edgeCell(edge)); }
  });

  const el = (tag, attrs, text) => {
    const element = doc.createElementNS("http://www.w3.org/2000/svg", tag);
    for (const [key, value] of Object.entries(attrs)) element.setAttribute(key, value);
    if (text != null) element.textContent = text;
    return element;
  };
  const svg = el("svg", { viewBox: `-3 -3 ${w + 6} ${h + 6}`, width: (w + 6) * DISPLAY_CELL / CELL,
    height: (h + 6) * DISPLAY_CELL / CELL, class: "shikaku-large-svg", role: "img",
    "font-family": '-apple-system, BlinkMacSystemFont, "Hiragino Sans", "Noto Sans JP", sans-serif' });
  svg.append(el("rect", { width: w, height: h, fill: WHITE }));
  // Keep fills below all lines, including lines on chunk boundaries.
  const fills = el("g", {}), lines = el("g", {});
  svg.append(fills, lines);
  const chunks = Array.from({ length: Math.ceil(n / CHUNK) }, () => {
    const areas = COLORS.map((fill, i) => el("path", { fill, class: ["shikaku-owned", "hw-step-recent", "hw-step-current"][i] }));
    const grid = el("path", { fill: "none", stroke: "var(--shikaku-grid, #aaa)", "stroke-width": 1, "stroke-dasharray": "3 3" });
    const borders = STROKES.map((stroke, i) => el("path", { fill: "none", stroke, "stroke-width": 3.5,
      class: `hw-step-wall${["", " hw-step-recent", " hw-step-current"][i]}` }));
    fills.append(...areas); lines.append(grid, ...borders);
    return { areas, grid, borders };
  });
  clues.forEach((clue, cell) => {
    if (clue === -1) return;
    const cx = (cell % cols + .5) * CELL, cy = (Math.floor(cell / cols) + .5) * CELL;
    svg.append(el("circle", { cx, cy, r: 14, fill: INK }));
    if (clue !== -2) svg.append(el("text", { x: cx, y: cy, fill: WHITE,
      "text-anchor": "middle", "dominant-baseline": "central", "font-size": Math.min(22, 40 / String(clue).length) }, clue));
  });
  const focus = el("g", {});
  svg.append(focus, el("rect", { width: w, height: h, fill: "none", stroke: INK, "stroke-width": 3.5 }));

  let previous, previousRecent, initialized = false;
  function update({ step, recentFrom, labels = {} } = {}) {
    const at = Number.isInteger(step) && step >= 0 && step <= moves.length && steps != null ? step : undefined;
    const progress = at !== undefined;
    const color = time => time === at && at > 0 ? 2 : time > recentFrom && time < at && moves[time - 1]?.basic ? 1 : 0;
    const dirty = new Set();
    if (!initialized || (previous !== undefined) !== progress) {
      chunks.forEach((_, chunk) => dirty.add(chunk));
    } else if (progress) {
      // Only changes between the old/new positions and their highlighted groups can affect pixels.
      const first = Math.max(0, Math.min(previous - 1, at - 1, previousRecent ?? previous, recentFrom ?? at));
      for (let i = first; i < Math.max(previous, at); i++) for (const chunk of changed[i]) dirty.add(chunk);
    }
    for (const index of dirty) {
      const areas = [[], [], []], borders = [[], [], []], grid = [];
      const known = cell => cellTime[cell] <= at;
      const edgePath = (edge, cell, other, path) => {
        if (wall[edge] && (!progress || edgeTime[edge] <= at)) borders[progress ? color(edgeTime[edge]) : 0].push(path);
        else if (!progress || (edgeTime[edge] > at && !(known(cell) && known(other) && owner[cell] === owner[other]))) grid.push(path);
      };
      for (let cell = index * CHUNK; cell < Math.min(n, (index + 1) * CHUNK); cell++) {
        const x = cell % cols * CELL, y = Math.floor(cell / cols) * CELL;
        if (progress && known(cell)) {
          const shade = color(cellTime[cell]);
          if (shade || rectTime[owner[cell]] > at) areas[shade].push(`M${x} ${y}h${CELL}v${CELL}h-${CELL}z`);
        }
        if (cell % cols + 1 < cols) edgePath(cell - Math.floor(cell / cols), cell, cell + 1, `M${x + CELL} ${y}v${CELL}`);
        if (cell + cols < n) edgePath(vertical + cell, cell, cell + cols, `M${x} ${y + CELL}h${CELL}`);
      }
      const paths = chunks[index];
      paths.areas.forEach((path, i) => path.setAttribute("d", areas[i].join("")));
      paths.borders.forEach((path, i) => path.setAttribute("d", borders[i].join("")));
      paths.grid.setAttribute("d", grid.join(""));
    }
    const current = moves[(at ?? 0) - 1];
    focus.replaceChildren();
    for (const cell of new Set(current?.focus ?? [])) focus.append(el("circle", { cx: (cell % cols + .5) * CELL, cy: (Math.floor(cell / cols) + .5) * CELL,
      r: 17, fill: "none", stroke: "var(--hw-step-seed, #af6206)", "stroke-width": 2, class: "hw-step-seed" }));
    for (const cell of new Set((current?.assumed ?? []).map(mark => mark.cell))) focus.append(el("rect", { x: cell % cols * CELL + 3, y: Math.floor(cell / cols) * CELL + 3,
      width: CELL - 6, height: CELL - 6, fill: "none", stroke: "var(--hw-step-assume, #575079)", "stroke-width": 2.5, "stroke-dasharray": "4 3", class: "hw-step-assumption" }));
    svg.classList.toggle("hw-step-board", progress);
    svg.setAttribute("aria-label", progress ? labels.step ?? "Solution steps" : raw.solutions === "1" || raw.solutions === "?" ? labels.answer ?? "Answer" : labels.problem ?? "Problem");
    previous = at; previousRecent = recentFrom; initialized = true;
  }
  return { svg, update };
}

// Use the scroll container's coordinates, without scrolling the surrounding document.
export function revealShikakuStep(board, svg, raw, step) {
  if (step === 0) { board.scrollLeft = board.scrollTop = 0; return; }
  const cells = raw.steps[step - 1]?.cells;
  if (!cells?.length) return;
  let left = raw.cols, top = raw.rows, right = 0, bottom = 0;
  for (const [cell] of cells) {
    const x = cell % raw.cols, y = Math.floor(cell / raw.cols);
    left = Math.min(left, x); right = Math.max(right, x + 1);
    top = Math.min(top, y); bottom = Math.max(bottom, y + 1);
  }
  const rect = svg.getBoundingClientRect(), frame = board.getBoundingClientRect();
  const scale = rect.width / (raw.cols * CELL + 6);
  const x = rect.left - frame.left + board.scrollLeft, y = rect.top - frame.top + board.scrollTop;
  left = x + (left * CELL + 3) * scale; right = x + (right * CELL + 3) * scale;
  top = y + (top * CELL + 3) * scale; bottom = y + (bottom * CELL + 3) * scale;
  if (left >= board.scrollLeft && right <= board.scrollLeft + board.clientWidth &&
      top >= board.scrollTop && bottom <= board.scrollTop + board.clientHeight) return;
  board.scrollLeft = (left + right - board.clientWidth) / 2;
  board.scrollTop = (top + bottom - board.clientHeight) / 2;
}
