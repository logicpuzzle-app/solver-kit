import { cspuzBoardSVG } from "./cspuz-board.js";
import { isLargeShikaku, largeShikakuBoard } from "./shikaku-large-board.js";
import { answerSVG } from "./numlin/answer.js";

const SVG_NS = "http://www.w3.org/2000/svg";
const CELL = 40;
// Numberlink boards use the full content width (main is 720px minus padding).
const NUMLIN_MAX_WIDTH = 680;
const ARROWS = { 1: "↑", 2: "↓", 3: "←", 4: "→" };
const FONT_FAMILY = '-apple-system, BlinkMacSystemFont, "Hiragino Sans", "Noto Sans JP", sans-serif';

export function boardSVG(raw, { doc = document, labels = {}, step, recentFrom } = {}) {
  if (!raw || typeof raw !== "object") return null;
  if (raw.engine === "cspuz") return cspuzBoardSVG(raw.board, { doc, labels, example: raw.example });
  if (raw.fallback?.engine === "cspuz") return cspuzBoardSVG(raw.fallback.board, { doc, labels });
  const renderers = {
    sudoku: sudokuSVG, slitherlink: slitherSVG, yajilin: yajilinSVG,
    nurikabe: nurikabeSVG, akari: akariSVG, masyu: masyuSVG, numlin: numlinSVG,
    heyawake: heyawakeSVG, hashi: hashiSVG, star_battle: starbattleSVG, nurimisaki: nurimisakiSVG, shakashaka: shakashakaSVG, lits: litsSVG, dbchoco: dbchocoSVG, shikaku: shikakuSVG,
  };
  const render = renderers[raw.kind];
  if (typeof render !== "function" || !Object.hasOwn(renderers, raw.kind)) return null;
  const width = raw.kind === "sudoku" ? raw.size : raw.kind === "numlin" ? raw.width : raw.cols;
  const height = raw.kind === "sudoku" ? raw.size : raw.kind === "numlin" ? raw.height : raw.rows;
  if (![width, height].every(n => Number.isInteger(n) && n > 0)) return null;
  const arrays = {
    sudoku: ["problem", "solution"], slitherlink: ["clues", "hlines", "vlines"],
    yajilin: ["clues", "blacks", "hlines", "vlines"], nurikabe: ["clues", "blacks", "whites"],
    akari: ["cells", "lit", "empties", "lamps"], masyu: ["whites", "blacks", "hlines", "vlines"],
    numlin: ["clues"], heyawake: ["vborders", "hborders", "clues", "blacks", "whites"],
    hashi: ["islands", "bridges"], star_battle: ["rooms", "stars"], nurimisaki: ["clues", "black"], shakashaka: ["clues", "cells"], lits: ["rooms", "black"], dbchoco: ["gray", "clues", "walls"], shikaku: ["clues", "walls", "numbers"],
  };
  if (!arrays[raw.kind].every(key => Array.isArray(raw[key]))) return null;
  if (raw.kind === "numlin" && raw.answer &&
      (raw.answer.width !== width || raw.answer.height !== height || !Array.isArray(raw.answer.links))) return null;
  if (isLargeShikaku(raw)) {
    const board = largeShikakuBoard(raw, { doc });
    board.update({ step, recentFrom, labels });
    return board.svg;
  }
  const svgEl = (tag, attrs, text) => {
    const el = doc.createElementNS(SVG_NS, tag);
    for (const [key, value] of Object.entries(attrs)) el.setAttribute(key, value);
    if (text != null) el.textContent = text;
    return el;
  };
  const progressFor = { yajilin: yajilinProgress, heyawake: heyawakeProgress, hashi: hashiProgress, star_battle: starbattleProgress, nurimisaki: nurimisakiProgress, shakashaka: shakashakaProgress, lits: litsProgress, dbchoco: dbchocoProgress, shikaku: shikakuProgress }[raw.kind];
  const progress = progressFor && Array.isArray(raw.steps) &&
    Number.isInteger(step) && step >= 0 && step <= raw.steps.length
    ? progressFor(raw.steps, step, recentFrom) : null;
  const root = render(raw, svgEl, labels, doc, progress);
  const answer = raw.kind === "numlin" ? !!raw.answer : raw.solutions === "1" || raw.solutions === "?" ||
    raw.kind === "sudoku" && raw.solution.some((value, i) => value && !raw.problem[i]);
  const attrs = { role: "img", "aria-label": progress ? labels.step ?? "Solution steps" : answer ? labels.answer ?? "Answer" : labels.problem ?? "Problem",
    "font-family": FONT_FAMILY, "font-size": 16, "font-weight": 400, fill: "#000", stroke: "none" };
  for (const [key, value] of Object.entries(attrs)) root.setAttribute(key, value);
  return root;
}

function numlinSVG(r, svgEl, labels, doc) {
  if (r.answer) {
    const svg = answerSVG(r.answer, r.clues, labels.answer ?? "Answer", { doc, detour: r.detour });
    svg.setAttribute("width", Math.min(r.width * CELL, NUMLIN_MAX_WIDTH));
    svg.removeAttribute("height");
    return svg;
  }
  const w = r.width * CELL, h = r.height * CELL;
  const svg = svgEl("svg", { viewBox: `-2 -2 ${w + 4} ${h + 4}`,
    width: Math.min(w, NUMLIN_MAX_WIDTH), role: "img", "aria-label": labels.problem ?? "Problem" });
  svg.append(svgEl("rect", { x: 0, y: 0, width: w, height: h, fill: "#fff" }));
  for (let x = 0; x <= r.width; x++) {
    svg.append(svgEl("line", { x1: x * CELL, y1: 0, x2: x * CELL, y2: h,
      stroke: "#aaa", "stroke-width": x === 0 || x === r.width ? 2.5 : 1 }));
  }
  for (let y = 0; y <= r.height; y++) {
    svg.append(svgEl("line", { x1: 0, y1: y * CELL, x2: w, y2: y * CELL,
      stroke: "#aaa", "stroke-width": y === 0 || y === r.height ? 2.5 : 1 }));
  }
  r.clues.forEach((clue, i) => {
    if (!clue) return;
    svg.append(svgEl("text", { x: (i % r.width + .5) * CELL,
      y: (Math.floor(i / r.width) + .5) * CELL + 1,
      "text-anchor": "middle", "dominant-baseline": "central",
      "font-size": clue >= 100 ? 14 : 20, "font-weight": 600, fill: "#111" }, clue));
  });
  return svg;
}

function sudokuSVG(r, svgEl) {
  const n = r.size;
  const w = n * CELL;
  const svg = svgEl("svg", { viewBox: `-2 -2 ${w + 4} ${w + 4}`, width: Math.min(w, 480) });
  svg.append(svgEl("rect", { x: 0, y: 0, width: w, height: w, fill: "#fff" }));
  for (let i = 0; i <= n; i++) {
    const thickH = i % r.block_height === 0 ? 2.5 : 1;
    const thickV = i % r.block_width === 0 ? 2.5 : 1;
    svg.append(svgEl("line", { x1: 0, y1: i * CELL, x2: w, y2: i * CELL,
      stroke: "#333", "stroke-width": thickH }));
    svg.append(svgEl("line", { x1: i * CELL, y1: 0, x2: i * CELL, y2: w,
      stroke: "#333", "stroke-width": thickV }));
  }
  const unique = r.solutions === "1";
  for (let y = 0; y < n; y++) {
    for (let x = 0; x < n; x++) {
      const i = y * n + x;
      const given = r.problem[i] !== 0;
      const byTechnique = r.solution[i] !== 0;
      // 唯一解のときだけ、手筋で届かないマスもバックトラック解で埋めて表示する
      const value = given
        ? r.problem[i]
        : byTechnique
          ? r.solution[i]
          : unique && r.full_solution
            ? r.full_solution[i]
            : 0;
      if (!value) continue;
      svg.append(svgEl("text", {
        x: x * CELL + CELL / 2, y: y * CELL + CELL / 2 + 1,
        "text-anchor": "middle", "dominant-baseline": "central",
        "font-size": n > 9 ? 16 : 22,
        "font-weight": given ? 700 : 400,
        fill: given ? "#111" : byTechnique ? "#2456d6" : "#9b59b6",
      }, value <= 9 ? String(value) : String.fromCharCode(55 + value)));
    }
  }
  return svg;
}

function slitherSVG(r, svgEl) {
  const M = 12; // 外周マージン(線が端の点の外へはみ出ないように)
  const w = r.cols * CELL;
  const h = r.rows * CELL;
  const svg = svgEl("svg", {
    viewBox: `${-M} ${-M} ${w + 2 * M} ${h + 2 * M}`,
    width: Math.min(w + 2 * M, 480),
  });
  svg.append(svgEl("rect", { x: -M, y: -M, width: w + 2 * M, height: h + 2 * M, fill: "#fff" }));
  for (let y = 0; y < r.rows; y++) {
    for (let x = 0; x < r.cols; x++) {
      const clue = r.clues[y * r.cols + x];
      if (clue < 0) continue;
      svg.append(svgEl("text", {
        x: x * CELL + CELL / 2, y: y * CELL + CELL / 2 + 1,
        "text-anchor": "middle", "dominant-baseline": "central",
        "font-size": 18, fill: "#111",
      }, String(clue)));
    }
  }
  const drawMarks = r.solutions === "1" || r.solutions === "?";
  if (drawMarks) {
    const lineAttr = { stroke: "#2456d6", "stroke-width": 4, "stroke-linecap": "round" };
    for (const [x, y] of r.hlines) {
      svg.append(svgEl("line", { ...lineAttr,
        x1: x * CELL, y1: y * CELL, x2: (x + 1) * CELL, y2: y * CELL }));
    }
    for (const [x, y] of r.vlines) {
      svg.append(svgEl("line", { ...lineAttr,
        x1: x * CELL, y1: y * CELL, x2: x * CELL, y2: (y + 1) * CELL }));
    }
  }
  for (let y = 0; y <= r.rows; y++) {
    for (let x = 0; x <= r.cols; x++) {
      svg.append(svgEl("circle", { cx: x * CELL, cy: y * CELL, r: 2.4, fill: "#444" }));
    }
  }
  return svg;
}

/** What the steps so far have decided. Each map goes from "x,y" to how recently: "current", "recent" or null. */
function yajilinProgress(steps, at, recentFrom) {
  const marks = { blacks: new Map(), whites: new Map(), hlines: new Map(), vlines: new Map(), hbars: new Map(), vbars: new Map() };
  for (let i = 0; i < at; i++) {
    const step = steps[i];
    const color = i === at - 1 ? "current" : i >= recentFrom && step.basic ? "recent" : null;
    for (const key of Object.keys(marks)) for (const [x, y] of step[key]) marks[key].set(`${x},${y}`, color);
  }
  return marks;
}

function yajilinStepMarks(r, svg, svgEl, progress) {
  const colors = {
    current: "var(--hw-step-current-stroke, #2456d6)",
    recent: "var(--hw-step-recent-stroke, #8aa0bb)",
  };
  const cls = (name, color) => `${name}${color ? ` hw-step-${color}` : ""}`;
  const at = key => key.split(",").map(Number);
  const clues = new Set(r.clues.map(clue => `${clue.x},${clue.y}`));
  // A cell with a line through it no longer needs its dot.
  const lined = new Set();
  for (const key of progress.hlines.keys()) { const [x, y] = at(key); lined.add(key); lined.add(`${x + 1},${y}`); }
  for (const key of progress.vlines.keys()) { const [x, y] = at(key); lined.add(key); lined.add(`${x},${y + 1}`); }
  for (const [key, color] of [...progress.whites, ...progress.blacks]) {
    if (!color) continue;
    const [x, y] = at(key);
    svg.append(svgEl("rect", { x: x * CELL, y: y * CELL, width: CELL, height: CELL, class: cls("hw-step-cell", color),
      fill: color === "current" ? "var(--hw-step-current-fill, #e3eeff)" : "var(--hw-step-recent-fill, #f2f6fd)" }));
  }
  for (const [key, color] of progress.blacks) {
    const [x, y] = at(key);
    svg.append(svgEl("rect", { x: x * CELL + 4, y: y * CELL + 4, width: CELL - 8, height: CELL - 8,
      fill: colors[color] ?? "#26262e", rx: 3, class: cls("hw-step-black", color) }));
  }
  for (const [key, color] of progress.whites) {
    if (lined.has(key) || progress.blacks.has(key)) continue;
    const [x, y] = at(key);
    svg.append(svgEl("circle", { cx: x * CELL + CELL / 2, cy: y * CELL + CELL / 2, r: 3,
      fill: colors[color] ?? "#8a8a96", class: cls("hw-step-white", color) }));
  }
  for (const [name, dx, dy] of [["hlines", 1, 0], ["vlines", 0, 1]]) {
    for (const [key, color] of progress[name]) {
      const [x, y] = at(key);
      svg.append(svgEl("line", { stroke: colors[color] ?? "#3b3f4a", "stroke-width": 4, "stroke-linecap": "round",
        class: cls("hw-step-line", color),
        x1: x * CELL + CELL / 2, y1: y * CELL + CELL / 2,
        x2: (x + dx) * CELL + CELL / 2, y2: (y + dy) * CELL + CELL / 2 }));
    }
  }
  // A segment known to carry no line: a small cross on the border it would have crossed.
  for (const [name, dx, dy] of [["hbars", 1, 0], ["vbars", 0, 1]]) {
    for (const [key, color] of progress[name]) {
      const [x, y] = at(key);
      // Next to a shaded cell or a clue the cross says nothing new.
      if ([key, `${x + dx},${y + dy}`].some(cell => progress.blacks.has(cell) || clues.has(cell))) continue;
      const cx = x * CELL + CELL / 2 + dx * CELL / 2, cy = y * CELL + CELL / 2 + dy * CELL / 2;
      svg.append(svgEl("path", { d: `M${cx - 4} ${cy - 4}L${cx + 4} ${cy + 4}M${cx - 4} ${cy + 4}L${cx + 4} ${cy - 4}`,
        fill: "none", stroke: colors[color] ?? "#8a8a96", "stroke-width": color === "current" ? 2.5 : 1.5,
        "stroke-linecap": "round", class: cls("hw-step-bar", color) }));
    }
  }
}

function yajilinSVG(r, svgEl, _labels, _doc, progress) {
  const w = r.cols * CELL;
  const h = r.rows * CELL;
  const svg = svgEl("svg", { viewBox: `-2 -2 ${w + 4} ${h + 4}`, width: Math.min(w, 480) });
  svg.append(svgEl("rect", { x: 0, y: 0, width: w, height: h, fill: "#fff" }));
  if (progress) svg.classList.add("hw-step-board");

  for (const c of r.clues) {
    svg.append(svgEl("rect", {
      x: c.x * CELL, y: c.y * CELL, width: CELL, height: CELL, fill: "#e3e3ea",
    }));
    if (c.num !== -3) {
      const num = c.num === -2 ? "?" : String(c.num);
      svg.append(svgEl("text", {
        x: c.x * CELL + CELL / 2 - 6, y: c.y * CELL + CELL / 2 + 1,
        "text-anchor": "middle", "dominant-baseline": "central",
        "font-size": 16, fill: "#111",
      }, num));
      svg.append(svgEl("text", {
        x: c.x * CELL + CELL / 2 + 8, y: c.y * CELL + CELL / 2 + 1,
        "text-anchor": "middle", "dominant-baseline": "central",
        "font-size": 14, fill: "#111",
      }, ARROWS[c.dir] ?? ""));
    }
  }
  // 解なし・複数解のときは途中の確定マークを描かない(誤解のもとになる)
  const drawMarks = r.solutions === "1" || r.solutions === "?";
  if (progress) yajilinStepMarks(r, svg, svgEl, progress);
  else if (drawMarks) {
    for (const [x, y] of r.blacks) {
      svg.append(svgEl("rect", {
        x: x * CELL + 4, y: y * CELL + 4, width: CELL - 8, height: CELL - 8,
        fill: "#26262e", rx: 3,
      }));
    }
    const lineAttr = { stroke: "#2456d6", "stroke-width": 4, "stroke-linecap": "round" };
    for (const [x, y] of r.hlines) {
      svg.append(svgEl("line", { ...lineAttr,
        x1: x * CELL + CELL / 2, y1: y * CELL + CELL / 2,
        x2: (x + 1) * CELL + CELL / 2, y2: y * CELL + CELL / 2 }));
    }
    for (const [x, y] of r.vlines) {
      svg.append(svgEl("line", { ...lineAttr,
        x1: x * CELL + CELL / 2, y1: y * CELL + CELL / 2,
        x2: x * CELL + CELL / 2, y2: (y + 1) * CELL + CELL / 2 }));
    }
  }
  for (let i = 0; i <= r.cols; i++) {
    svg.append(svgEl("line", { x1: i * CELL, y1: 0, x2: i * CELL, y2: h, stroke: "#aaa", "stroke-width": i === 0 || i === r.cols ? 2.5 : 1 }));
  }
  for (let i = 0; i <= r.rows; i++) {
    svg.append(svgEl("line", { x1: 0, y1: i * CELL, x2: w, y2: i * CELL, stroke: "#aaa", "stroke-width": i === 0 || i === r.rows ? 2.5 : 1 }));
  }
  return svg;
}

function nurikabeSVG(r, svgEl) {
  const w = r.cols * CELL;
  const h = r.rows * CELL;
  const svg = svgEl("svg", { viewBox: `-2 -2 ${w + 4} ${h + 4}`, width: Math.min(w, 480) });
  svg.append(svgEl("rect", { x: 0, y: 0, width: w, height: h, fill: "#fff" }));

  // 解なし・複数解のときは途中の確定マークを描かない(誤解のもとになる)
  const drawMarks = r.solutions === "1" || r.solutions === "?";
  if (drawMarks) {
    for (const [x, y] of r.blacks) {
      svg.append(svgEl("rect", {
        x: x * CELL, y: y * CELL, width: CELL, height: CELL, fill: "#26262e",
      }));
    }
    // 白と確定したマスは点で示す。塗らないのは、未確定との差を出しつつ
    // 「白は最初からそこにある」という見え方を保つため。
    for (const [x, y] of r.whites) {
      svg.append(svgEl("circle", {
        cx: x * CELL + CELL / 2, cy: y * CELL + CELL / 2, r: 2.5, fill: "#b9b9c4",
      }));
    }
  }

  for (let y = 0; y < r.rows; y++) {
    for (let x = 0; x < r.cols; x++) {
      const clue = r.clues[y * r.cols + x];
      if (clue === -1) continue;
      svg.append(svgEl("rect", {
        x: x * CELL, y: y * CELL, width: CELL, height: CELL, fill: "#e3e3ea",
      }));
      svg.append(svgEl("text", {
        x: x * CELL + CELL / 2, y: y * CELL + CELL / 2 + 1,
        "text-anchor": "middle", "dominant-baseline": "central",
        "font-size": clue >= 100 ? 12 : 16, fill: "#111",
      }, clue === -2 ? "?" : String(clue)));
    }
  }

  for (let i = 0; i <= r.cols; i++) {
    svg.append(svgEl("line", { x1: i * CELL, y1: 0, x2: i * CELL, y2: h, stroke: "#aaa", "stroke-width": i === 0 || i === r.cols ? 2.5 : 1 }));
  }
  for (let i = 0; i <= r.rows; i++) {
    svg.append(svgEl("line", { x1: 0, y1: i * CELL, x2: w, y2: i * CELL, stroke: "#aaa", "stroke-width": i === 0 || i === r.rows ? 2.5 : 1 }));
  }
  return svg;
}

function heyawakeProgress(steps, at, recentFrom) {
  const blacks = [], whites = [], recent = [];
  for (let i = 0; i < at; i++) {
    for (const cell of steps[i].cells) {
      (cell[2] ? blacks : whites).push(cell);
      if (i >= recentFrom && i < at - 1 && steps[i].level === 1) recent.push(cell);
    }
  }
  return { blacks, whites, recent, current: steps[at - 1] };
}

function heyawakeStepOverlay(svg, svgEl, current) {
  const seed = current.seed?.room ?? current.seed?.window ?? (current.seed?.cell ? [current.seed.cell] : []);
  const marked = new Set(seed.map(([x, y]) => `${x},${y}`));
  const edges = [];
  for (const [x, y] of seed) {
    const l = x * CELL, t = y * CELL, r = l + CELL, b = t + CELL;
    if (!marked.has(`${x},${y - 1}`)) edges.push(`M${l} ${t}H${r}`);
    if (!marked.has(`${x},${y + 1}`)) edges.push(`M${l} ${b}H${r}`);
    if (!marked.has(`${x - 1},${y}`)) edges.push(`M${l} ${t}V${b}`);
    if (!marked.has(`${x + 1},${y}`)) edges.push(`M${r} ${t}V${b}`);
  }
  if (edges.length) svg.append(svgEl("path", {
    class: "hw-step-seed", d: edges.join(" "), fill: "none",
    stroke: "var(--hw-step-seed, #af6206)", "stroke-width": 3.5, "stroke-dasharray": "6 4",
  }));
  for (const [x, y, color] of current.assume) {
    const cx = x * CELL + 29, cy = y * CELL + 11;
    const stroke = "var(--hw-step-assume, #575079)";
    const mark = svgEl("g", { class: "hw-step-assumption" });
    mark.append(
      svgEl("circle", { cx, cy, r: 6.5, fill: color ? "var(--hw-step-assume-black, #c2bdd2)" : "#fff", stroke, "stroke-width": 1.6 }),
      svgEl("path", { d: `M${cx - 4} ${cy + 4}l8 -8`, stroke, "stroke-width": 1.6 }),
    );
    svg.append(mark);
  }
}

function heyawakeSVG(r, svgEl, _labels, _doc, progress) {
  const w = r.cols * CELL;
  const h = r.rows * CELL;
  const svg = svgEl("svg", { viewBox: `-2 -2 ${w + 4} ${h + 4}`, width: Math.min(w, 480) });
  svg.append(svgEl("rect", { x: 0, y: 0, width: w, height: h, fill: "#fff" }));

  // 解なし・複数解のときは途中の確定マークを描かない(誤解のもとになる)
  const drawMarks = r.solutions === "1" || r.solutions === "?";
  const black = new Set();
  const cellKey = (x, y) => y * r.cols + x;
  const recent = progress && new Set(progress.recent.map(([x, y]) => cellKey(x, y)));
  const current = progress?.current;
  const clues = progress && new Set(r.clues.map(([x, y]) => cellKey(x, y)));
  if (progress) svg.classList.add("hw-step-board");
  if (drawMarks) {
    for (const [x, y] of progress?.blacks ?? r.blacks) {
      const key = cellKey(x, y);
      black.add(key);
      svg.append(svgEl("rect", {
        x: x * CELL, y: y * CELL, width: CELL, height: CELL,
        fill: recent?.has(key) ? "var(--hw-step-recent-black, #666e80)" : "#26262e",
        ...(progress && { class: "hw-step-black" }),
      }));
    }
    for (const [x, y, color] of progress?.recent ?? []) {
      svg.append(svgEl("rect", {
        class: "hw-step-recent", x: x * CELL + 4, y: y * CELL + 4, width: CELL - 8, height: CELL - 8,
        fill: color ? "none" : "var(--hw-step-recent-fill, #f2f6fd)",
        stroke: "var(--hw-step-recent-stroke, #8aa0bb)", "stroke-width": 1.4, "stroke-dasharray": "2 3",
      }));
    }
    for (const [x, y, color] of current?.cells ?? []) {
      svg.append(svgEl("rect", {
        class: "hw-step-current", x: x * CELL + 3, y: y * CELL + 3, width: CELL - 6, height: CELL - 6, rx: 2,
        fill: color ? "none" : "var(--hw-step-current-fill, #e3eeff)",
        stroke: color ? "var(--hw-step-current-on-black, #89b6ff)" : "var(--hw-step-current-stroke, #2456d6)",
        "stroke-width": 2.5,
      }));
    }
    for (const [x, y] of progress?.whites ?? r.whites) {
      svg.append(svgEl("circle", {
        cx: x * CELL + CELL / 2, cy: y * CELL + (clues?.has(cellKey(x, y)) ? CELL - 8 : CELL / 2),
        r: 2.5, fill: "#b9b9c4", ...(progress && { class: "hw-step-white" }),
      }));
    }
  }

  // 数字は部屋の左上のマスに書く。そのマスが黒なら白抜きにする。白の点とは重ねない
  for (const [x, y, clue] of r.clues) {
    const onBlack = black.has(y * r.cols + x);
    if (!onBlack && !progress) {
      svg.append(svgEl("rect", {
        x: x * CELL + 6, y: y * CELL + 6, width: CELL - 12, height: CELL - 12, fill: "#fff",
      }));
    }
    svg.append(svgEl("text", {
      x: x * CELL + CELL / 2, y: y * CELL + CELL / 2 + 1,
      "text-anchor": "middle", "dominant-baseline": "central",
      "font-size": clue >= 100 ? 12 : 16, fill: onBlack ? "#f2f2f5" : "#111",
    }, clue < 0 ? "?" : String(clue)));
  }

  for (let i = 1; i < r.cols; i++) {
    svg.append(svgEl("line", { x1: i * CELL, y1: 0, x2: i * CELL, y2: h, stroke: "#aaa", "stroke-width": 1 }));
  }
  for (let i = 1; i < r.rows; i++) {
    svg.append(svgEl("line", { x1: 0, y1: i * CELL, x2: w, y2: i * CELL, stroke: "#aaa", "stroke-width": 1 }));
  }
  // 部屋の境界は細い罫線の上に太線で重ねる
  const border = { stroke: "#111", "stroke-width": 2.5, "stroke-linecap": "square" };
  for (let y = 0; y < r.rows; y++) {
    for (let x = 0; x + 1 < r.cols; x++) {
      if (!r.vborders[y * (r.cols - 1) + x]) continue;
      svg.append(svgEl("line", { x1: (x + 1) * CELL, y1: y * CELL, x2: (x + 1) * CELL, y2: (y + 1) * CELL, ...border }));
    }
  }
  for (let y = 0; y + 1 < r.rows; y++) {
    for (let x = 0; x < r.cols; x++) {
      if (!r.hborders[y * r.cols + x]) continue;
      svg.append(svgEl("line", { x1: x * CELL, y1: (y + 1) * CELL, x2: (x + 1) * CELL, y2: (y + 1) * CELL, ...border }));
    }
  }
  svg.append(svgEl("rect", { x: 0, y: 0, width: w, height: h, fill: "none", stroke: "#111", "stroke-width": 2.5 }));
  if (current) heyawakeStepOverlay(svg, svgEl, current);
  return svg;
}

function akariSVG(r, svgEl) {
  const w = r.cols * CELL;
  const h = r.rows * CELL;
  const svg = svgEl("svg", { viewBox: `-2 -2 ${w + 4} ${h + 4}`, width: Math.min(w, 480) });
  svg.append(svgEl("rect", { x: 0, y: 0, width: w, height: h, fill: "#fff" }));

  const drawMarks = r.solutions === "1" || r.solutions === "?";
  if (drawMarks) {
    for (const [x, y] of r.lit) {
      svg.append(svgEl("rect", {
        x: x * CELL, y: y * CELL, width: CELL, height: CELL, fill: "#fdf3d8",
      }));
    }
  }

  for (let y = 0; y < r.rows; y++) {
    for (let x = 0; x < r.cols; x++) {
      const cell = r.cells[y * r.cols + x];
      if (cell === -1) continue;
      svg.append(svgEl("rect", {
        x: x * CELL, y: y * CELL, width: CELL, height: CELL, fill: "#26262e",
      }));
      if (cell >= 0) {
        svg.append(svgEl("text", {
          x: x * CELL + CELL / 2, y: y * CELL + CELL / 2 + 1,
          "text-anchor": "middle", "dominant-baseline": "central",
          "font-size": 16, fill: "#f2f2f5",
        }, String(cell)));
      }
    }
  }

  if (drawMarks) {
    // 照明を置かないと決まったマスは点。未確定との差を出すため
    for (const [x, y] of r.empties) {
      svg.append(svgEl("circle", {
        cx: x * CELL + CELL / 2, cy: y * CELL + CELL / 2, r: 2, fill: "#c3bda9",
      }));
    }
    for (const [x, y] of r.lamps) {
      svg.append(svgEl("circle", {
        cx: x * CELL + CELL / 2, cy: y * CELL + CELL / 2,
        r: CELL * 0.3, fill: "#f0b429", stroke: "#8a5a00", "stroke-width": 1.2,
      }));
    }
  }

  for (let i = 0; i <= r.cols; i++) {
    svg.append(svgEl("line", { x1: i * CELL, y1: 0, x2: i * CELL, y2: h, stroke: "#aaa", "stroke-width": i === 0 || i === r.cols ? 2.5 : 1 }));
  }
  for (let i = 0; i <= r.rows; i++) {
    svg.append(svgEl("line", { x1: 0, y1: i * CELL, x2: w, y2: i * CELL, stroke: "#aaa", "stroke-width": i === 0 || i === r.rows ? 2.5 : 1 }));
  }
  return svg;
}

function masyuSVG(r, svgEl) {
  const w = r.cols * CELL;
  const h = r.rows * CELL;
  const svg = svgEl("svg", { viewBox: `-2 -2 ${w + 4} ${h + 4}`, width: Math.min(w, 480) });
  svg.append(svgEl("rect", { x: 0, y: 0, width: w, height: h, fill: "#fff" }));

  // 解なし・複数解のときは途中の確定マークを描かない(誤解のもとになる)
  const drawMarks = r.solutions === "1" || r.solutions === "?";
  if (drawMarks) {
    const lineAttr = { stroke: "#2456d6", "stroke-width": 4, "stroke-linecap": "round" };
    for (const [x, y] of r.hlines) {
      svg.append(svgEl("line", { ...lineAttr,
        x1: x * CELL + CELL / 2, y1: y * CELL + CELL / 2,
        x2: (x + 1) * CELL + CELL / 2, y2: y * CELL + CELL / 2 }));
    }
    for (const [x, y] of r.vlines) {
      svg.append(svgEl("line", { ...lineAttr,
        x1: x * CELL + CELL / 2, y1: y * CELL + CELL / 2,
        x2: x * CELL + CELL / 2, y2: (y + 1) * CELL + CELL / 2 }));
    }
  }
  for (const [x, y] of r.whites) {
    svg.append(svgEl("circle", {
      cx: x * CELL + CELL / 2, cy: y * CELL + CELL / 2, r: CELL * 0.32,
      fill: "#fff", stroke: "#111", "stroke-width": 2,
    }));
  }
  for (const [x, y] of r.blacks) {
    svg.append(svgEl("circle", {
      cx: x * CELL + CELL / 2, cy: y * CELL + CELL / 2, r: CELL * 0.32,
      fill: "#26262e",
    }));
  }
  for (let i = 0; i <= r.cols; i++) {
    svg.append(svgEl("line", { x1: i * CELL, y1: 0, x2: i * CELL, y2: h, stroke: "#aaa", "stroke-width": i === 0 || i === r.cols ? 2.5 : 1 }));
  }
  for (let i = 0; i <= r.rows; i++) {
    svg.append(svgEl("line", { x1: 0, y1: i * CELL, x2: w, y2: i * CELL, stroke: "#aaa", "stroke-width": i === 0 || i === r.rows ? 2.5 : 1 }));
  }
  return svg;
}

function hashiProgress(steps, at, recentFrom) {
  const edges = new Map();
  const totals = new Map();
  for (let i = 0; i < at; i++) {
    for (const [x1, y1, x2, y2, count] of steps[i].bridges) {
      const key = [x1, y1, x2, y2].join(",");
      if (!edges.has(key)) edges.set(key, { edge: [x1, y1, x2, y2], marks: [] });
      const mark = i === at - 1 ? "current" : i >= recentFrom && steps[i].basic ? "recent" : null;
      for (let n = 0; n < count; n++) edges.get(key).marks.push(mark);
      for (const point of [[x1, y1], [x2, y2]]) {
        const id = point.join(",");
        totals.set(id, (totals.get(id) ?? 0) + count);
      }
    }
  }
  return { edges, totals, current: steps[at - 1] };
}

function hashiSVG(r, svgEl, labels, doc, progress) {
  const w = r.cols * CELL, h = r.rows * CELL;
  const svg = svgEl("svg", { viewBox: `-2 -2 ${w + 4} ${h + 4}`, width: Math.min(w, 480) });
  svg.append(svgEl("rect", { x: 0, y: 0, width: w, height: h, fill: "#fff" }));
  const center = coordinate => (coordinate + 0.5) * CELL;
  const colors = {
    current: "var(--hw-step-current-stroke, #2456d6)",
    recent: "var(--hw-step-recent-stroke, #8aa0bb)",
    seed: "var(--hw-step-seed, #af6206)",
    assume: "var(--hw-step-assume, #575079)",
  };
  const confirmed = progress ? [...progress.edges.values()] : r.solutions === "1"
    ? r.bridges.map(([x1, y1, x2, y2, count]) => ({ edge: [x1, y1, x2, y2], marks: Array(count).fill(null) })) : [];
  const endpoints = ([x1, y1, x2, y2], offset) => {
    const dx = x1 === x2 ? offset : 0;
    const dy = y1 === y2 ? offset : 0;
    return { x1: center(x1) + dx, y1: center(y1) + dy, x2: center(x2) + dx, y2: center(y2) + dy };
  };
  const offsets = count => count === 2 ? [-CELL / 10, CELL / 10] : [0];
  for (const { edge, marks } of confirmed) {
    offsets(marks.length).forEach((offset, i) => {
      const mark = marks[i];
      svg.append(svgEl("line", {
        ...endpoints(edge, offset),
        stroke: colors[mark] ?? "#008000", "stroke-width": mark === "current" ? 3.5 : 2.5,
        ...(mark && { class: `hw-step-${mark}` }),
      }));
    });
  }

  const current = progress?.current;
  const hasBridge = edge => progress.edges.has(edge.slice(0, 4).join(","));
  function cross(edge, mark, dashed = false) {
    const { x1, y1, x2, y2 } = endpoints(edge, hasBridge(edge) ? 10 : 0);
    const x = (x1 + x2) / 2, y = (y1 + y2) / 2, size = 4;
    svg.append(svgEl("path", {
      d: `M${x - size} ${y - size}l${2 * size} ${2 * size}m0 ${-2 * size}l${-2 * size} ${2 * size}`,
      fill: "none", stroke: colors[mark], "stroke-width": 2,
      ...(dashed && { "stroke-dasharray": "3 2" }),
      class: `hw-step-${mark}`,
    }));
  }
  function trialBridges(row, start) {
    for (const edge of row.bridges) {
      for (const offset of offsets(edge[4])) {
        const { x1, y1, x2, y2 } = endpoints(edge, offset + (hasBridge(edge) ? 10 : 0));
        svg.append(svgEl("path", {
          d: `M${x1} ${y1}L${x2} ${y2}`, fill: "none",
          stroke: colors.assume, "stroke-width": start ? 2.5 : 1.5,
          "stroke-dasharray": "5 3", class: "hw-step-assumption",
        }));
      }
    }
  }
  if (progress) svg.classList.add("hw-step-board");
  if (current?.trial?.rows.length) {
    const [start, ...rows] = current.trial.rows;
    trialBridges(start, true);
    for (const edge of start.blocked) cross(edge, "assume", true);
    for (const row of rows) if (row.kind !== "excluded") trialBridges(row, false);
  }
  for (const edge of current?.blocked ?? []) cross(edge, "current");
  const checked = new Set(current?.checked.map(point => point.join(",")));
  const targets = new Set(current?.targets.map(point => point.join(",")));
  for (const [x, y, number] of r.islands) {
    const key = [x, y].join(",");
    const mark = targets.has(key) ? "current" : checked.has(key) ? "seed" : null;
    if (mark) svg.append(svgEl("circle", {
      cx: center(x), cy: center(y), r: CELL * 0.47,
      fill: "none", stroke: colors[mark], "stroke-width": 2,
      ...(mark === "seed" && { "stroke-dasharray": "4 3" }),
      class: `hw-step-${mark}`,
    }));
    const complete = progress && number >= 0 && (progress.totals.get(key) ?? 0) === number;
    svg.append(svgEl("circle", {
      cx: center(x), cy: center(y), r: CELL * 0.4,
      fill: complete ? "#e9e9ef" : "#fff", stroke: "#111", "stroke-width": 2,
    }));
    if (number >= 0) svg.append(svgEl("text", {
      x: center(x), y: center(y), "text-anchor": "middle",
      "dominant-baseline": "central", "font-size": 20, fill: "#111",
    }, number));
  }
  return svg;
}

function starbattleProgress(steps, at, recentFrom) {
  const marks = new Map();
  for (let i = 0; i < at; i++) {
    const step = steps[i];
    const color = i === at - 1 ? "current" : i >= recentFrom && step.basic ? "recent" : null;
    for (const cell of step.stars) marks.set(cell, { star: true, color });
    for (const cell of step.crosses) marks.set(cell, { star: false, color });
  }
  return { marks, current: steps[at - 1], complete: at === steps.length };
}

function starbattleSVG(r, svgEl, _labels, _doc, progress) {
  const w = r.cols * CELL, h = r.rows * CELL;
  const svg = svgEl("svg", { viewBox: `-2 -2 ${w + 4} ${h + 4}`, width: Math.min(w, 480) });
  svg.append(svgEl("rect", { x: 0, y: 0, width: w, height: h, fill: "#fff" }));
  if (progress) svg.classList.add("hw-step-board");
  const marks = progress?.marks ?? new Map(
    (r.solutions === "1" ? r.stars : []).map(cell => [cell, { star: true }]));
  const current = progress?.current;
  const focus = new Set(current?.focus ?? []);
  // The kit can finish once all stars are placed, leaving implicit crosses.
  if (progress?.complete) {
    for (let i = 0; i < r.rooms.length; i++) {
      if (!marks.has(i)) marks.set(i, { star: false });
    }
  }
  const colors = {
    current: "var(--hw-step-current-stroke, #2456d6)",
    recent: "var(--hw-step-recent-stroke, #8aa0bb)",
  };
  for (let i = 0; i < r.rooms.length; i++) {
    const x = i % r.cols * CELL, y = Math.floor(i / r.cols) * CELL;
    const cx = x + CELL / 2, cy = y + CELL / 2;
    const mark = marks.get(i);
    if (mark?.color === "current") {
      svg.append(svgEl("rect", { x, y, width: CELL, height: CELL,
        class: "hw-step-current", fill: "var(--hw-step-current-fill, #e3eeff)" }));
    } else if (focus.has(i)) {
      svg.append(svgEl("rect", { x, y, width: CELL, height: CELL,
        class: "hw-step-seed", fill: "var(--hw-step-seed, #af6206)", "fill-opacity": .15 }));
    }
    if (mark?.star) {
      const points = Array.from({ length: 10 }, (_, j) => {
        const angle = j * Math.PI / 5 - Math.PI / 2;
        const radius = CELL * (j % 2 ? .13 : .3);
        return `${cx + radius * Math.cos(angle)},${cy + radius * Math.sin(angle)}`;
      }).join(" ");
      svg.append(svgEl("polygon", { points, fill: colors[mark.color] ?? "#111",
        ...(mark.color && { class: `hw-step-${mark.color}` }) }));
    } else if (mark) {
      const d = CELL * .15;
      svg.append(svgEl("path", {
        d: `M${cx-d} ${cy-d} L${cx+d} ${cy+d} M${cx-d} ${cy+d} L${cx+d} ${cy-d}`,
        fill: "none", stroke: colors[mark.color] ?? "#888", "stroke-width": 1.5,
        ...(mark.color && { class: `hw-step-${mark.color}` }),
      }));
    }
    if (current?.assumed?.cell === i) {
      svg.append(svgEl("rect", { x: x + 3, y: y + 3, width: CELL - 6, height: CELL - 6,
        fill: "none", stroke: "var(--hw-step-assume, #575079)", "stroke-width": 2,
        "stroke-dasharray": "5 3", class: "hw-step-assumption" }));
    }
  }
  for (let x = 1; x < r.cols; x++) {
    svg.append(svgEl("line", { x1: x * CELL, y1: 0, x2: x * CELL, y2: h, stroke: "#aaa", "stroke-width": 1 }));
  }
  for (let y = 1; y < r.rows; y++) {
    svg.append(svgEl("line", { x1: 0, y1: y * CELL, x2: w, y2: y * CELL, stroke: "#aaa", "stroke-width": 1 }));
  }
  const border = { stroke: "#111", "stroke-width": 2.5, "stroke-linecap": "square" };
  for (let y = 0; y < r.rows; y++) {
    for (let x = 0; x < r.cols; x++) {
      const i = y * r.cols + x;
      if (x + 1 < r.cols && r.rooms[i] !== r.rooms[i + 1]) {
        svg.append(svgEl("line", { x1: (x + 1) * CELL, y1: y * CELL, x2: (x + 1) * CELL, y2: (y + 1) * CELL, ...border }));
      }
      if (y + 1 < r.rows && r.rooms[i] !== r.rooms[i + r.cols]) {
        svg.append(svgEl("line", { x1: x * CELL, y1: (y + 1) * CELL, x2: (x + 1) * CELL, y2: (y + 1) * CELL, ...border }));
      }
    }
  }
  svg.append(svgEl("rect", { x: 0, y: 0, width: w, height: h, fill: "none", stroke: "#111", "stroke-width": 2.5 }));
  return svg;
}

function nurimisakiProgress(steps, at, recentFrom) {
  const marks = new Map();
  for (let i = 0; i < at; i++) {
    const step = steps[i];
    const color = i === at - 1 ? "current" : i >= recentFrom && step.basic ? "recent" : null;
    for (const cell of step.black) marks.set(cell, { black: true, color });
    for (const cell of step.white) marks.set(cell, { black: false, color });
  }
  return { marks, current: steps[at - 1] };
}

function nurimisakiSVG(r, svgEl, _labels, _doc, progress) {
  const w = r.cols * CELL, h = r.rows * CELL;
  const svg = svgEl("svg", { viewBox: `-2 -2 ${w + 4} ${h + 4}`, width: Math.min(w, 480) });
  svg.append(svgEl("rect", { x: 0, y: 0, width: w, height: h, fill: "#fff" }));
  if (progress) svg.classList.add("hw-step-board");
  const marks = progress?.marks ?? new Map(r.black.map(cell => [cell, { black: true }]));
  const current = progress?.current;
  const focus = new Set(current?.focus ?? []);
  const assumed = new Set((current?.assumed ?? []).map(mark => mark.cell));
  const chain = new Map((current?.chain ?? []).map(mark => [mark.cell, mark.black]));
  const colors = {
    current: "var(--hw-step-current-stroke, #2456d6)",
    recent: "var(--hw-step-recent-stroke, #8aa0bb)",
  };
  const seed = "var(--hw-step-seed, #af6206)";
  for (let i = 0; i < r.clues.length; i++) {
    const x = i % r.cols * CELL, y = Math.floor(i / r.cols) * CELL;
    const cx = x + CELL / 2, cy = y + CELL / 2;
    const mark = marks.get(i);
    const clue = r.clues[i];
    const isCurrent = mark?.color === "current";
    if (isCurrent && !mark.black) {
      svg.append(svgEl("rect", { x, y, width: CELL, height: CELL,
        class: "hw-step-current", fill: "var(--hw-step-current-fill, #e3eeff)" }));
    } else if (!isCurrent && focus.has(i) && !mark?.black) {
      svg.append(svgEl("rect", { x, y, width: CELL, height: CELL,
        class: "hw-step-seed", fill: seed, "fill-opacity": .15 }));
    }
    if (mark?.black) {
      svg.append(svgEl("rect", { x, y, width: CELL, height: CELL,
        fill: colors[mark.color] ?? "#111",
        class: `hw-step-black${mark.color ? ` hw-step-${mark.color}` : ""}` }));
      if (!isCurrent && focus.has(i)) {
        svg.append(svgEl("rect", { x: x + 4, y: y + 4, width: CELL - 8, height: CELL - 8,
          fill: "none", stroke: seed, "stroke-width": 2, class: "hw-step-seed" }));
      }
    } else if (mark && clue === -1) {
      svg.append(svgEl("circle", { cx, cy, r: 2.5, fill: colors[mark.color] ?? "#888",
        class: `hw-step-white${mark.color ? ` hw-step-${mark.color}` : ""}` }));
    }
    // What would follow from the assumption: drawn faintly, never as a decided mark.
    const follow = isCurrent ? undefined : chain.get(i);
    if (follow === true) {
      svg.append(svgEl("rect", { x: x + 5, y: y + 5, width: CELL - 10, height: CELL - 10,
        fill: "var(--hw-step-assume, #575079)", "fill-opacity": .35, class: "hw-step-chain hw-step-chain-black" }));
    } else if (follow === false) {
      svg.append(svgEl("circle", { cx, cy, r: 5, fill: "#fff",
        stroke: "var(--hw-step-assume, #575079)", "stroke-width": 1.5, class: "hw-step-chain hw-step-chain-white" }));
    }
    if (assumed.has(i)) {
      svg.append(svgEl("rect", { x: x + 3, y: y + 3, width: CELL - 6, height: CELL - 6,
        fill: "none", stroke: isCurrent && mark.black ? "#fff" : "var(--hw-step-assume, #575079)", "stroke-width": 2,
        "stroke-dasharray": "5 3", class: "hw-step-assumption" }));
    }
    if (clue >= 0) {
      svg.append(svgEl("circle", { cx, cy, r: CELL * .35, fill: "none", stroke: "#111", "stroke-width": 1.5 }));
      if (clue > 0) svg.append(svgEl("text", { x: cx, y: cy, "text-anchor": "middle",
        "dominant-baseline": "central", fill: "#111" }, clue));
    }
  }
  for (let x = 1; x < r.cols; x++) {
    svg.append(svgEl("line", { x1: x * CELL, y1: 0, x2: x * CELL, y2: h, stroke: "#aaa", "stroke-width": 1 }));
  }
  for (let y = 1; y < r.rows; y++) {
    svg.append(svgEl("line", { x1: 0, y1: y * CELL, x2: w, y2: y * CELL, stroke: "#aaa", "stroke-width": 1 }));
  }
  svg.append(svgEl("rect", { x: 0, y: 0, width: w, height: h, fill: "none", stroke: "#111", "stroke-width": 2.5 }));
  return svg;
}

function shakashakaProgress(steps, at, recentFrom) {
  const marks = new Map();
  for (let i = 0; i < at; i++) {
    const step = steps[i];
    const color = i === at - 1 ? "current" : i >= recentFrom && step.basic ? "recent" : null;
    for (const cell of step.white) marks.set(cell, { state: 0, color });
    for (const cell of step.shaded) marks.set(cell, { state: 5, color });
    for (const [cell, state] of step.triangles) marks.set(cell, { state, color });
  }
  return { marks, current: steps[at - 1] };
}

function shakashakaSVG(r, svgEl, _labels, _doc, progress) {
  const w = r.cols * CELL, h = r.rows * CELL;
  const svg = svgEl("svg", { viewBox: `-2 -2 ${w + 4} ${h + 4}`, width: Math.min(w, 480) });
  svg.append(svgEl("rect", { x: 0, y: 0, width: w, height: h, fill: "#fff" }));
  if (progress) svg.classList.add("hw-step-board");
  const marks = progress?.marks ?? new Map(r.cells.map((state, cell) => [cell, { state }]).filter(([, mark]) => mark.state));
  const current = progress?.current;
  const focus = new Set(current?.focus ?? []);
  const chain = new Map(current?.chain ?? []);
  const colors = { current: "var(--hw-step-current-stroke, #2456d6)", recent: "var(--hw-step-recent-stroke, #8aa0bb)" };
  const assume = "var(--hw-step-assume, #575079)";
  for (let i = 0; i < r.clues.length; i++) {
    const x = i % r.cols * CELL, y = Math.floor(i / r.cols) * CELL;
    const cx = x + CELL / 2, cy = y + CELL / 2;
    const mark = marks.get(i);
    const rect = { x, y, width: CELL, height: CELL };
    const drawMark = (state, fill, cls, opacity = 1) => {
      const attrs = { fill, class: cls, "fill-opacity": opacity };
      if (state === 0) svg.append(svgEl("circle", { cx, cy, r: 2.5, ...attrs }));
      else if (state === 5) svg.append(svgEl("polygon", { points: `${cx},${cy-5} ${cx+5},${cy} ${cx},${cy+5} ${cx-5},${cy}`, ...attrs }));
      else {
        const corners = [[x,y],[x+CELL,y],[x+CELL,y+CELL],[x,y+CELL]];
        const points = [state-1, state%4, (state+2)%4].map(j => corners[j].join(",")).join(" ");
        svg.append(svgEl("polygon", { points, ...attrs }));
      }
    };
    if (r.clues[i] >= -1) {
      svg.append(svgEl("rect", { ...rect, fill: "#111" }));
      if (focus.has(i)) svg.append(svgEl("rect", { x: x+3, y: y+3, width: CELL-6, height: CELL-6, fill: "none", stroke: "var(--hw-step-seed, #af6206)", "stroke-width": 2, class: "hw-step-seed" }));
      if (r.clues[i] >= 0) svg.append(svgEl("text", { x: cx, y: cy, fill: "#fff", "text-anchor": "middle", "dominant-baseline": "central" }, r.clues[i]));
    } else {
      if (mark?.color === "current") svg.append(svgEl("rect", { ...rect, class: "hw-step-current", fill: "var(--hw-step-current-fill, #e3eeff)" }));
      else if (focus.has(i)) svg.append(svgEl("rect", { ...rect, class: "hw-step-seed", fill: "var(--hw-step-seed, #af6206)", "fill-opacity": .15 }));
      if (mark) drawMark(mark.state, colors[mark.color] ?? (mark.state === 0 || mark.state === 5 ? "#888" : "#111"), `hw-step-${mark.state === 0 ? "white" : mark.state === 5 ? "shaded" : "triangle"}${mark.color ? " hw-step-" + mark.color : ""}`);
      if (chain.has(i) && mark?.color !== "current") drawMark(chain.get(i), assume, "hw-step-chain", .35);
      if (current?.assumed?.cell === i) {
        if (current.rounds) drawMark(current.assumed.state, assume, "hw-step-chain", .35);
        svg.append(svgEl("rect", { x: x+3, y: y+3, width: CELL-6, height: CELL-6, fill: "none", stroke: assume, "stroke-width": 2, "stroke-dasharray": "5 3", class: "hw-step-assumption" }));
      }
    }
  }
  for (let x = 1; x < r.cols; x++) svg.append(svgEl("line", { x1: x*CELL, y1: 0, x2: x*CELL, y2: h, stroke: "#aaa", "stroke-width": 1 }));
  for (let y = 1; y < r.rows; y++) svg.append(svgEl("line", { x1: 0, y1: y*CELL, x2: w, y2: y*CELL, stroke: "#aaa", "stroke-width": 1 }));
  svg.append(svgEl("rect", { x: 0, y: 0, width: w, height: h, fill: "none", stroke: "#111", "stroke-width": 2.5 }));
  return svg;
}

function litsProgress(steps, at, recentFrom) { return nurimisakiProgress(steps, at, recentFrom); }

function litsSVG(r, svgEl, _labels, _doc, progress) {
  const w = r.cols * CELL, h = r.rows * CELL;
  const svg = svgEl("svg", { viewBox: `-2 -2 ${w + 4} ${h + 4}`, width: Math.min(w, 480) });
  svg.append(svgEl("rect", { x: 0, y: 0, width: w, height: h, fill: "#fff" }));
  if (progress) svg.classList.add("hw-step-board");
  const marks = progress?.marks ?? new Map(r.black.map(cell => [cell, { black: true }]));
  const current = progress?.current;
  const focus = new Set(current?.focus ?? []);
  const assumed = new Set((current?.assumed ?? []).map(mark => mark.cell));
  const chain = new Map((current?.chain ?? []).map(([cell, black]) => [cell, Boolean(black)]));
  const colors = {
    current: "var(--hw-step-current-stroke, #2456d6)",
    recent: "var(--hw-step-recent-stroke, #8aa0bb)",
  };
  const seed = "var(--hw-step-seed, #af6206)";
  for (let i = 0; i < r.rooms.length; i++) {
    const x = i % r.cols * CELL, y = Math.floor(i / r.cols) * CELL;
    const cx = x + CELL / 2, cy = y + CELL / 2;
    const mark = marks.get(i);
    const isCurrent = mark?.color === "current";
    if (isCurrent && !mark.black) {
      svg.append(svgEl("rect", { x, y, width: CELL, height: CELL,
        class: "hw-step-current", fill: "var(--hw-step-current-fill, #e3eeff)" }));
    } else if (!isCurrent && focus.has(i) && !mark?.black) {
      svg.append(svgEl("rect", { x, y, width: CELL, height: CELL,
        class: "hw-step-seed", fill: seed, "fill-opacity": .15 }));
    }
    if (mark?.black) {
      svg.append(svgEl("rect", { x, y, width: CELL, height: CELL,
        fill: colors[mark.color] ?? "#111",
        class: `hw-step-black${mark.color ? ` hw-step-${mark.color}` : ""}` }));
      if (!isCurrent && focus.has(i)) {
        svg.append(svgEl("rect", { x: x + 4, y: y + 4, width: CELL - 8, height: CELL - 8,
          fill: "none", stroke: seed, "stroke-width": 2, class: "hw-step-seed" }));
      }
    } else if (mark) {
      svg.append(svgEl("circle", { cx, cy, r: 2.5, fill: colors[mark.color] ?? "#888",
        class: `hw-step-white${mark.color ? ` hw-step-${mark.color}` : ""}` }));
    }
    // What would follow from the assumption: drawn faintly, never as a decided mark.
    const follow = isCurrent ? undefined : chain.get(i);
    if (follow === true) {
      svg.append(svgEl("rect", { x: x + 5, y: y + 5, width: CELL - 10, height: CELL - 10,
        fill: "var(--hw-step-assume, #575079)", "fill-opacity": .35, class: "hw-step-chain hw-step-chain-black" }));
    } else if (follow === false) {
      svg.append(svgEl("circle", { cx, cy, r: 5, fill: "#fff",
        stroke: "var(--hw-step-assume, #575079)", "stroke-width": 1.5, class: "hw-step-chain hw-step-chain-white" }));
    }
    if (assumed.has(i)) {
      svg.append(svgEl("rect", { x: x + 3, y: y + 3, width: CELL - 6, height: CELL - 6,
        fill: "none", stroke: isCurrent && mark.black ? "#fff" : "var(--hw-step-assume, #575079)", "stroke-width": 2,
        "stroke-dasharray": "5 3", class: "hw-step-assumption" }));
    }

  }
  for (let x = 1; x < r.cols; x++) {
    svg.append(svgEl("line", { x1: x * CELL, y1: 0, x2: x * CELL, y2: h, stroke: "#aaa", "stroke-width": 1 }));
  }
  for (let y = 1; y < r.rows; y++) {
    svg.append(svgEl("line", { x1: 0, y1: y * CELL, x2: w, y2: y * CELL, stroke: "#aaa", "stroke-width": 1 }));
  }
  const selected = new Set(current?.rooms ?? []);
  for (let i = 0; i < r.rooms.length; i++) {
    const x = i % r.cols, y = Math.floor(i / r.cols);
    const room = r.rooms[i];
    const same = (dx, dy) => x + dx >= 0 && x + dx < r.cols &&
      y + dy >= 0 && y + dy < r.rows && r.rooms[(y + dy) * r.cols + x + dx] === room;
    const left = !same(-1, 0), right = !same(1, 0);
    const top = !same(0, -1), bottom = !same(0, 1);
    const inset = 3;
    // At a concave corner, extend the inset edge to meet the neighbouring edge.
    const endInset = (wall, diagonal) => wall ? inset : diagonal ? -inset : 0;
    const edges = [
      [left, 0, 0, 0, CELL, inset, endInset(top, same(-1, -1)), inset, CELL - endInset(bottom, same(-1, 1))],
      [right, CELL, 0, CELL, CELL, CELL - inset, endInset(top, same(1, -1)), CELL - inset, CELL - endInset(bottom, same(1, 1))],
      [top, 0, 0, CELL, 0, endInset(left, same(-1, -1)), inset, CELL - endInset(right, same(1, -1)), inset],
      [bottom, 0, CELL, CELL, CELL, endInset(left, same(-1, 1)), CELL - inset, CELL - endInset(right, same(1, 1)), CELL - inset],
    ];
    for (const [edge, x1, y1, x2, y2, sx1, sy1, sx2, sy2] of edges) {
      if (!edge) continue;
      svg.append(svgEl("line", { x1: x * CELL + x1, y1: y * CELL + y1,
        x2: x * CELL + x2, y2: y * CELL + y2, stroke: "#111", "stroke-width": 2.5 }));
      if (selected.has(room)) {
        svg.append(svgEl("line", { x1: x * CELL + sx1, y1: y * CELL + sy1,
          x2: x * CELL + sx2, y2: y * CELL + sy2,
          stroke: seed, "stroke-width": 1.5, class: "hw-step-seed" }));
      }
    }
  }
  svg.append(svgEl("rect", { x: 0, y: 0, width: w, height: h, fill: "none", stroke: "#111", "stroke-width": 2.5 }));
  return svg;
}

function dbchocoProgress(steps, at, recentFrom) {
  const marks = new Map();
  for (let i = 0; i < at; i++) {
    const step = steps[i];
    const color = i === at - 1 ? "current" : i >= recentFrom && step.basic ? "recent" : null;
    for (const edge of step.wall) marks.set(edge, { wall: true, color });
    for (const edge of step.open) marks.set(edge, { wall: false, color });
  }
  return { marks, current: steps[at - 1] };
}

function dbchocoSVG(r, svgEl, _labels, _doc, progress) {
  const w = r.cols * CELL, h = r.rows * CELL;
  const svg = svgEl("svg", { viewBox: `-3 -3 ${w + 6} ${h + 6}`, width: Math.min(w, 480) });
  const ink = "var(--dbchoco-wall, #111)", white = "var(--dbchoco-white, #fff)";
  const assume = "var(--hw-step-assume, #575079)";
  const colors = {
    current: "var(--hw-step-current-stroke, #2456d6)",
    recent: "var(--hw-step-recent-stroke, #8aa0bb)",
  };
  svg.append(svgEl("rect", { x: 0, y: 0, width: w, height: h, fill: white }));
  if (progress) svg.classList.add("hw-step-board");
  const current = progress?.current;
  const focus = new Set(current?.focus ?? []);
  r.gray.forEach((gray, i) => {
    const x = i % r.cols * CELL, y = Math.floor(i / r.cols) * CELL;
    if (gray) svg.append(svgEl("rect", { x, y, width: CELL, height: CELL, fill: "var(--dbchoco-gray, #d6d6d6)" }));
    if (focus.has(i)) svg.append(svgEl("rect", { x, y, width: CELL, height: CELL,
      class: "hw-step-seed", fill: "var(--hw-step-seed, #af6206)", "fill-opacity": .25 }));
    if (r.clues[i] !== -1) svg.append(svgEl("text", { x: x + CELL / 2, y: y + CELL / 2,
      "text-anchor": "middle", "dominant-baseline": "central", fill: ink,
      "font-size": r.clues[i] >= 100 ? 14 : 20 }, r.clues[i] === -2 ? "?" : r.clues[i]));
  });
  const grid = { stroke: "var(--dbchoco-grid, #aaa)", "stroke-width": 1, "stroke-dasharray": "3 3" };
  for (let x = CELL; x < w; x += CELL) svg.append(svgEl("line", { x1: x, y1: 0, x2: x, y2: h, ...grid }));
  for (let y = CELL; y < h; y += CELL) svg.append(svgEl("line", { x1: 0, y1: y, x2: w, y2: y, ...grid }));
  const verticalCount = (r.cols - 1) * r.rows;
  function markEdge(edge, wall, stroke, className, extra = {}, inset = 0, crossSize = 4) {
    const vertical = edge < verticalCount;
    const index = vertical ? edge : edge - verticalCount;
    const x = vertical ? (index % (r.cols - 1) + 1) * CELL : (index % r.cols + .5) * CELL;
    const y = vertical ? (Math.floor(index / (r.cols - 1)) + .5) * CELL : (Math.floor(index / r.cols) + 1) * CELL;
    const half = CELL / 2 - inset;
    const path = wall ? (vertical ? `M${x} ${y - half}V${y + half}` : `M${x - half} ${y}H${x + half}`)
      : `M${x - crossSize} ${y - crossSize}L${x + crossSize} ${y + crossSize}M${x + crossSize} ${y - crossSize}L${x - crossSize} ${y + crossSize}`;
    svg.append(svgEl("path", { d: path, fill: "none", stroke, "stroke-width": wall ? 3.5 : 2,
      class: className, "data-edge": edge, ...extra }));
  }
  const marks = progress?.marks ?? new Map(r.walls.map(edge => [edge, { wall: true }]));
  for (const [edge, wall] of current?.chain ?? []) {
    if (!marks.has(edge)) markEdge(edge, !!wall, assume, "hw-step-chain", { "stroke-opacity": .35 }, 3);
  }
  for (const [edge, mark] of marks) {
    const stroke = colors[mark.color] ?? (mark.wall ? ink : "var(--dbchoco-open, #aaa)");
    markEdge(edge, mark.wall, stroke, `hw-step-${mark.wall ? "wall" : "open"}${mark.color ? ` hw-step-${mark.color}` : ""}`);
  }
  // Inset the dashed assumption so both the actual decision and the assumption remain visible.
  for (const { edge, wall } of current?.assumed ?? []) {
    if (!wall) markEdge(edge, false, white, "hw-step-assumption-halo", { "stroke-width": 5 }, 0, 6);
    markEdge(edge, wall, assume, "hw-step-assumption", {
      "stroke-dasharray": wall ? "5 4" : "3 2", "stroke-width": wall ? 3.5 : 2.5,
    }, 5, 6);
  }
  svg.append(svgEl("rect", { x: 0, y: 0, width: w, height: h, fill: "none", stroke: ink, "stroke-width": 3.5 }));
  return svg;
}

function shikakuProgress(steps, at, recentFrom) {
  const cells = new Map(), fixed = new Set(), marks = new Map();
  for (let i = 0; i < at; i++) {
    const step = steps[i];
    const color = i === at - 1 ? "current" : i >= recentFrom && step.basic ? "recent" : null;
    for (const [cell, number] of step.cells) cells.set(cell, { number, color });
    for (const id of step.rects) fixed.add(id);
    for (const edge of step.wall) marks.set(edge, { wall: true, color });
    for (const edge of step.open) marks.set(edge, { wall: false, color });
  }
  return { cells, fixed, marks, current: steps[at - 1] };
}

function shikakuSVG(r, svgEl, _labels, _doc, progress) {
  const w = r.cols * CELL, h = r.rows * CELL;
  const svg = svgEl("svg", { viewBox: `-3 -3 ${w + 6} ${h + 6}`, width: Math.min(w, 480) });
  const ink = "var(--shikaku-wall, #111)", white = "var(--shikaku-white, #fff)";
  const stroke = {
    current: "var(--hw-step-current-stroke, #2456d6)",
    recent: "var(--hw-step-recent-stroke, #8aa0bb)",
  };
  const fill = {
    current: "var(--hw-step-current-fill, #e3eeff)",
    recent: "var(--hw-step-recent-fill, #f2f6fd)",
  };
  svg.append(svgEl("rect", { x: 0, y: 0, width: w, height: h, fill: white }));
  const cells = progress?.cells ?? new Map(), fixed = progress?.fixed ?? new Set();
  const marks = progress?.marks ?? new Map(r.walls.map(edge => [edge, { wall: true }]));
  if (progress) {
    svg.classList.add("hw-step-board");
    const laterRects = new Set(r.steps.flatMap(step => step.rects));
    const laterWalls = new Set(r.steps.flatMap(step => step.wall));
    // Clue ownership, singleton rectangles and their boundaries precede the recorded moves.
    r.numbers.forEach((cell, number) => {
      cells.set(cell, { number });
      if (!laterRects.has(number)) fixed.add(number);
    });
    for (const edge of r.walls) if (!laterWalls.has(edge)) marks.set(edge, { wall: true });
    for (const [cell, { number, color }] of cells) {
      if (!color && fixed.has(number)) continue;
      svg.append(svgEl("rect", { x: cell % r.cols * CELL, y: Math.floor(cell / r.cols) * CELL,
        width: CELL, height: CELL, fill: fill[color] ?? "var(--shikaku-owned, #eee)",
        class: color ? `hw-step-${color}` : "shikaku-owned", "data-cell": cell }));
    }
  }
  const grid = { stroke: "var(--shikaku-grid, #aaa)", "stroke-width": 1, "stroke-dasharray": "3 3" };
  function edgeLine(edge, a, b, x1, y1, x2, y2) {
    const mark = marks.get(edge);
    if (mark?.wall) {
      svg.append(svgEl("line", { x1, y1, x2, y2, stroke: stroke[mark.color] ?? ink, "stroke-width": 3.5,
        class: `hw-step-wall${mark.color ? " hw-step-" + mark.color : ""}`, "data-edge": edge }));
    } else if (!mark && !(cells.has(a) && cells.get(a).number === cells.get(b)?.number)) {
      svg.append(svgEl("line", { x1, y1, x2, y2, ...grid }));
    } else if (!progress) {
      svg.append(svgEl("line", { x1, y1, x2, y2, ...grid }));
    }
  }
  const verticalCount = (r.cols - 1) * r.rows;
  for (let y = 0; y < r.rows; y++) {
    for (let x = 0; x < r.cols; x++) {
      const a = y * r.cols + x;
      if (x + 1 < r.cols) edgeLine(y * (r.cols - 1) + x, a, a + 1, (x + 1) * CELL, y * CELL, (x + 1) * CELL, (y + 1) * CELL);
      if (y + 1 < r.rows) edgeLine(verticalCount + a, a, a + r.cols, x * CELL, (y + 1) * CELL, (x + 1) * CELL, (y + 1) * CELL);
    }
  }
  r.clues.forEach((clue, i) => {
    if (clue === -1) return;
    const cx = (i % r.cols + .5) * CELL, cy = (Math.floor(i / r.cols) + .5) * CELL;
    svg.append(svgEl("circle", { cx, cy, r: 14, fill: ink }));
    if (clue !== -2) svg.append(svgEl("text", { x: cx, y: cy, fill: white,
      "text-anchor": "middle", "dominant-baseline": "central",
      "font-size": Math.min(20, 40 / String(clue).length) }, clue));
  });
  for (const cell of new Set(progress?.current?.focus ?? [])) {
    svg.append(svgEl("circle", { cx: (cell % r.cols + .5) * CELL, cy: (Math.floor(cell / r.cols) + .5) * CELL,
      r: 17, fill: "none", stroke: "var(--hw-step-seed, #af6206)", "stroke-width": 2, class: "hw-step-seed" }));
  }
  for (const cell of new Set((progress?.current?.assumed ?? []).map(mark => mark.cell))) {
    svg.append(svgEl("rect", { x: cell % r.cols * CELL + 3, y: Math.floor(cell / r.cols) * CELL + 3,
      width: CELL - 6, height: CELL - 6, fill: "none", stroke: "var(--hw-step-assume, #575079)",
      "stroke-width": 2.5, "stroke-dasharray": "4 3", class: "hw-step-assumption" }));
  }
  svg.append(svgEl("rect", { x: 0, y: 0, width: w, height: h, fill: "none", stroke: ink, "stroke-width": 3.5 }));
  return svg;
}
