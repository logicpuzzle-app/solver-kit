import { I18N, t, currentLang, setLang, applyStatic } from "./i18n.js";
import { isNumlinUrl, localizeNumlinResult } from "./numlin.js";
import { solve as solveSDK, supportedKind } from "./sdk/v1/index.js";
import { CSPUZ_KINDS } from "./sdk/cspuz-kinds.js";
import { resolveEngine, resolveThreads, snapThreads } from "./sdk/options.js";
import { boardSVG } from "./board.js";
import { isLargeShikaku, largeShikakuBoard, revealShikakuStep } from "./shikaku-large-board.js";
import { RATING_MIN, RATING_MAX, shownRating, starsOf } from "./sdk/rating.js";

const $ = (id) => document.getElementById(id);

let solveController = null;
let solveSeq = 0;
let lastResult = null;
let lastProgress = null;
// 答えを先に出して、難易度を測っているあいだ(へやわけ・橋をかけろ)。
// "steps" は、難易度まで出して、手順だけを長い上限で求めているあいだ(ぬりみさき)。
let measuring = false;
let lastError = null;
const stepBox = $("hw-steps");
const stepRange = $("hw-step-range");
const groupBasics = $("hw-step-group");
let stepAt = 0;
let recentFrom;
let activeStepType;
let largeBoard = null;

function renderProgress() {
  const p = lastProgress;
  $("solve-progress").textContent = p ? t(p.engine === "dfs"
    ? p.stage === "continuation" ? "progress_dfs_continuation" : "progress_dfs" : "progress_sat", {
    done: p.done, total: p.total, threads: p.threads, direction: p.direction,
    seconds: (p.wall_ms / 1000).toFixed(1),
    estimate: p.percent == null ? "" : t("progress_estimate", { n: p.percent.toFixed(1) }),
  }) : t(measuring === "steps" ? "steps_measuring" : measuring ? "rating_measuring" : "solving");
}

function applyLanguage() {
  applyStatic();
  const button = $("solve");
  if (button.disabled) {
    const spin = document.createElement("span");
    spin.className = "spinner";
    button.replaceChildren(spin, t("solving_button"));
  } else button.textContent = t("solve");
  if (lastResult && !$("output").hidden) render(lastResult);
  if (lastError && !$("error").hidden) {
    $("error").textContent = lastError.i18nKey ? t(lastError.i18nKey) : String(lastError.message ?? lastError);
  }
  renderProgress();
}

const list = $("supported-kinds");
for (const { ja, en } of CSPUZ_KINDS) {
  const item = document.createElement("li");
  item.textContent = `${ja} / ${en}`;
  list.append(item);
}
applyLanguage();
for (const input of document.querySelectorAll('[name="language"]')) {
  input.addEventListener("change", () => {
    if (input.checked && input.value !== currentLang()) {
      setLang(input.value);
      applyLanguage();
    }
  });
}

const form = $("form");
const params = new URLSearchParams(location.search);
let savedEngine, savedThreads;
try {
  savedEngine = localStorage.getItem("numlin-engine");
  savedThreads = localStorage.getItem("numlin-threads");
} catch {}
const requestedEngine = params.get("engine") ?? savedEngine;
form.elements.engine.value = requestedEngine === "dfs" || requestedEngine === "sat" ? requestedEngine : "auto";
const requestedThreads = params.has("threads") ? Number(params.get("threads")) : savedThreads;
let settingsOpen = params.has("engine") || params.has("threads");   // 設定アイコンで開閉。URL で指定があれば開いて見せる
function updateNumlinOptions(requested) {
  if (requested !== undefined) {
    // URL の threads は必ず 1/2/4/8 のどれかに丸める（範囲外や 0 は自動の値）。保存値は "auto" も可。
    if (requested === "auto" || requested === null) form.elements.threads.value = "auto";
    else { const n = Number(requested); form.elements.threads.value = String(snapThreads(Number.isInteger(n) && n > 0 ? n : resolveThreads())); }
  }
  const numlin = isNumlinUrl($("url").value);
  $("numlin-settings").hidden = !numlin;
  $("numlin-settings").setAttribute("aria-expanded", String(settingsOpen));
  $("numlin-options").hidden = !(numlin && settingsOpen);
  const engine = resolveEngine($("url").value, form.elements.engine.value), threads = resolveThreads(form.elements.threads.value);
  form.dataset.autoEngine = engine; form.dataset.autoThreads = String(threads);
  $("numlin-auto").textContent = t("auto_choice", { engine: t(engine), threads });
}
$("numlin-settings").addEventListener("click", () => { settingsOpen = !settingsOpen; updateNumlinOptions(); });
function rememberNumlinOptions() {
  try {
    localStorage.setItem("numlin-engine", form.elements.engine.value);
    localStorage.setItem("numlin-threads", form.elements.threads.value);
  } catch {}
}
if (params.has("url")) $("url").value = params.get("url");
updateNumlinOptions(requestedThreads);
$("url").addEventListener("input", () => updateNumlinOptions());
if (params.has("engine") || params.has("threads")) rememberNumlinOptions();
for (const control of document.querySelectorAll('[name="engine"], [name="threads"]')) {
  control.addEventListener("change", () => {
    updateNumlinOptions();
    rememberNumlinOptions();
  });
}

function cancelSolve() {
  if (!solveController) return false;
  const controller = solveController;
  solveController = null;
  controller.abort();
  return true;
}

$("changelog-open").addEventListener("click", () => $("changelog").showModal());
window.addEventListener("pagehide", cancelSolve);

// 難しい盤面は仮置きを深く潜るので数十秒かかることがある。待てないときは止められる。
$("cancel").addEventListener("click", () => {
  if (!cancelSolve()) return;
  $("solving").hidden = true;
  const button = $("solve");
  button.disabled = false;
  button.textContent = t("solve");
});

$("form").addEventListener("submit", async (e) => {
  e.preventDefault();
  await solve($("url").value);
});

async function solve(input) {
  const text = input.trim();
  if (!text) return;
  cancelSolve();
  const run = ++solveSeq;
  const button = $("solve");
  button.disabled = true;
  const spin = document.createElement("span");
  spin.className = "spinner";
  button.replaceChildren(spin, t("solving_button"));
  lastResult = null;
  largeBoard = null;
  stepBox.hidden = true;
  stepBox.open = false;
  stepAt = 0;
  recentFrom = undefined;
  activeStepType = undefined;
  groupBasics.checked = true;
  lastProgress = null;
  lastError = null;
  measuring = false;
  $("error").hidden = true;
  $("output").hidden = true;
  $("solving").hidden = false;
  $("solve-progress").textContent = t("solving");
  try {
    if (isNumlinUrl(text)) rememberNumlinOptions();
    solveController = new AbortController();
    const result = await solveSDK(text, {
      engine: form.elements.engine.value,
      threads: form.elements.threads.value,
      signal: solveController.signal,
      // 既定の上限で解ききれなかった盤面は、難易度を出したあとで手順だけを求め直す
      steps: true,
      // 上限で打ち切らない。既定の上限で止まった盤面は、使える手がなくなるまで解き続ける（中止ボタンで止められる）
      unlimited: true,
      onProgress: p => {
        if (run !== solveSeq) return;
        lastProgress = p;
        renderProgress();
      },
      // 答えと解の数を先に見せる。難易度は測り終えたら同じ場所に入る
      onPartial: partial => {
        if (run !== solveSeq || partial.status !== "ok") return;
        measuring = partial.raw.steps_pending ? "steps" : true;
        render(partial.raw);
        renderProgress();
      },
    });
    if (run !== solveSeq) return;
    if (result.raw.kind === "numlin") render(localizeNumlinResult(result.raw));
    else if (result.status === "ok") render(result.raw.engine === "cspuz" ? result : result.raw);
    else if (result.status !== "aborted") {
      throw Object.assign(new Error(result.error), { i18nKey: !supportedKind(text) ? "unsupported_puzzle" : result.kind === "shikaku" && result.errorKey === "error_dimensions" ? "shikaku_too_large" : result.errorKey === "solver_failed" ? result.errorKey : undefined });
    }
  } catch (err) {
    if (run === solveSeq && String(err?.message) !== "cancelled") {
      lastError = err;
      $("error").textContent = err.i18nKey ? t(err.i18nKey) : String(err?.message ?? err);
      $("error").hidden = false;
    }
  } finally {
    if (run === solveSeq) {
      solveController = null;
      measuring = false;
      // 中断や失敗で難易度が届かなかったら、「測定中」のまま残さない
      if (lastResult?.rating_pending) render({ ...lastResult, rating_pending: false, rating_stopped: true });
      else if (lastResult?.steps_pending) render({ ...lastResult, steps_pending: false });
      $("solving").hidden = true;
      button.disabled = false;
      button.textContent = t("solve");
    }
  }
}

function render(r) {
  lastResult = r;
  stepBox.hidden = !["yajilin", "heyawake", "hashi", "star_battle", "nurimisaki", "shakashaka", "lits", "dbchoco", "shikaku"].includes(r.kind) || r.solutions !== "1" || !r.steps?.length;
  if (!stepBox.hidden) {
    const hashi = r.kind === "hashi";
    const starbattle = r.kind === "star_battle";
    const nurimisaki = ["nurimisaki", "shakashaka", "lits", "dbchoco", "shikaku"].includes(r.kind);
    const yajilin = r.kind === "yajilin";
    stepBox.classList.toggle("yajilin-steps", yajilin);
    stepBox.classList.toggle("hashi-steps", hashi);
    stepBox.classList.toggle("starbattle-steps", starbattle);
    stepBox.classList.toggle("nurimisaki-steps", nurimisaki);
    stepBox.classList.toggle("dbchoco-steps", r.kind === "dbchoco");
    stepBox.classList.toggle("shikaku-steps", r.kind === "shikaku");
    const chainLegend = stepBox.querySelector(".hw-legend-chain");
    chainLegend.hidden = !nurimisaki || r.kind === "shikaku";
    chainLegend.dataset.i18n = ["shakashaka", "lits", "dbchoco"].includes(r.kind) ? "shakashaka_step_chain" : "nurimisaki_step_chain";
    chainLegend.textContent = t(chainLegend.dataset.i18n);
    for (const key of ["current", "seed", "assume"]) {
      const item = stepBox.querySelector(`.hw-legend-${key}`);
      item.dataset.i18n = `${nurimisaki ? key === "current" ? "hw" : key === "assume" ? "nurimisaki" : "sb" : starbattle || yajilin ? "sb" : hashi && key !== "assume" ? "hashi" : "hw"}_step_${key}`;
      if (r.kind === "shikaku") item.dataset.i18n = `shikaku_step_${key}`;
      if (r.kind === "dbchoco") item.dataset.i18n = `dbchoco_step_${key}`;
      if (r.kind === "lits" && key === "assume") item.dataset.i18n = "sb_step_assume";
      item.textContent = t(item.dataset.i18n);
      // ヤジリンの手順は、根拠のマスと仮定を持たない。
      item.hidden = yajilin && key !== "current";
    }
  }
  $("board-heading").hidden = true;
  if (r.raw?.engine === "cspuz") renderCspuz(r);
  else if (r.kind === "sudoku") renderSudoku(r);
  else if (r.kind === "slitherlink") renderSlither(r);
  else if (r.kind === "nurikabe") renderNurikabe(r);
  else if (r.kind === "akari") renderAkari(r);
  else if (r.kind === "masyu") renderMasyu(r);
  else if (r.kind === "heyawake") renderHeyawake(r);
  else if (r.kind === "hashi") renderHashi(r);
  else if (r.kind === "star_battle") renderStarbattle(r);
  else if (r.kind === "nurimisaki") renderNurimisaki(r);
  else if (r.kind === "lits") renderLits(r);
  else if (r.kind === "dbchoco") renderDbchoco(r);
  else if (r.kind === "shikaku") renderShikaku(r);
  else if (r.kind === "shakashaka") renderShakashaka(r);
  else if (r.kind === "numlin") renderNumlin(r);
  else renderYajilin(r);
  $("output").hidden = false;
}

function stars(n) {
  const span = document.createElement("span");
  span.className = "stars";
  for (let i = 1; i <= 5; i++) {
    const s = document.createElement("span");
    s.textContent = "★";
    if (i > n) s.className = "off";
    span.append(s);
  }
  return span;
}

// 1.00〜5.99 のスケールに ★1〜5 の範囲を示し、現在値の位置にマーカーを置くバー(★n は n.00〜n.99)
function ratingBar(rating) {
  const wrap = document.createElement("div");
  wrap.className = "rating-bar";
  const active = starsOf(rating);
  for (let k = 1; k <= 5; k++) {
    const seg = document.createElement("div");
    seg.className = `rating-seg${k === active ? " active" : ""}`;
    seg.textContent = String(k);
    wrap.append(seg);
  }
  const clamped = Math.min(RATING_MAX, Math.max(RATING_MIN, rating));
  const marker = document.createElement("div");
  marker.className = "rating-marker";
  marker.style.left = `${((clamped - RATING_MIN) / (RATING_MAX - RATING_MIN)) * 100}%`;
  wrap.append(marker);
  return wrap;
}

function verdict({ starCount, label, sub, tone, rating }) {
  const v = $("verdict");
  v.className = tone ?? "";
  v.replaceChildren();
  if (starCount != null) v.append(stars(starCount));
  const l = document.createElement("span");
  l.className = "label";
  l.textContent = label;
  v.append(l);
  if (rating != null) v.append(ratingBar(rating));
  if (sub) {
    const s = document.createElement("span");
    s.className = "sub";
    s.textContent = sub;
    v.append(s);
  }
}

function details(rows) {
  const dl = $("detail");
  dl.replaceChildren();
  for (const [k, v] of rows) {
    const dt = document.createElement("dt");
    dt.textContent = k;
    const dd = document.createElement("dd");
    dd.textContent = v;
    dl.append(dt, dd);
  }
}

// When cspuz completed the board, the "partial solution shown" notes no longer hold.
function filled(r, key) {
  return r.fallback?.engine === "cspuz" ? `${key}_filled` : key;
}

function replaceBoard(r, step) {
  const board = $("board");
  const labels = { answer: t("answer"), problem: t("problem"), step: t("hw_steps") };
  if (isLargeShikaku(r) && r.engine !== "cspuz" && !r.fallback) {
    board.classList.add("shikaku-large-board");
    if (largeBoard?.raw !== r) {
      largeBoard = { raw: r, ...largeShikakuBoard(r) };
      board.replaceChildren(largeBoard.svg);
    }
    largeBoard.update({ step, recentFrom, labels });
    if (step !== undefined) revealShikakuStep(board, largeBoard.svg, r, step);
    return;
  }
  largeBoard = null;
  if (board.classList.contains("shikaku-large-board")) board.removeAttribute("class");
  const svg = boardSVG(r, { step, recentFrom, labels });
  if (svg && r.kind === "numlin" && r.answer) svg.classList.add("numlin-answer");
  $("board").replaceChildren(...(svg ? [svg] : []));
}

function renderCspuz(r) {
  verdict({ label: t({ "1": "unique_solution", "2+": "multiple_solutions", "0": "no_solution", "?": "undetermined" }[r.solutions]),
    tone: r.solutions === "?" ? "warn" : r.solutions === "1" ? "" : "bad" });
  const heading = $("board-heading");
  const key = r.solutions === "2+" && r.answerKind === "common" ? "common_cells"
    : r.solutions === "2+" && r.answerKind === "example" ? "example_solution" : null;
  heading.hidden = !key;
  heading.textContent = key ? t(key) : "";
  replaceBoard(r.raw);
  if (r.kind === "shikaku" && Math.max(r.raw.board.width, r.raw.board.height) > 48) {
    $("board").classList.add("shikaku-large-board");
  }
  details([
    [t("puzzle"), r.displayName ? `${r.displayName.ja} / ${r.displayName.en}` : r.kind],
    [t("engine"), "cspuz_core（MIT）"],
    [t("elapsed"), `${(r.elapsedMs / 1000).toFixed(3)} s`],
  ]);
}

function renderNumlin(r) {
  const complete = r.status === "complete";
  verdict({
    label: !complete ? t("stopped_error") : r.answers >= 2 ? t("multiple_solutions") : r.answers === 1 ? t("unique_solution") : t("no_solution"),
    sub: complete && r.detour ? t("detour_note") : t("numlin_difficulty"),
    tone: !complete ? "warn" : r.answers === 1 ? "" : "bad",
  });
  replaceBoard(r);
  if (r.error) {
    $("error").textContent = t("numlin_failed", { error: r.error_key ? t(r.error_key) : r.error });
    $("error").hidden = false;
  }
  details([
    [t("board_size"), r.width ? `${r.width}×${r.height}` : "—"],
    [t("answers_limit"), complete ? r.detour || r.engine === "dfs" && r.answers >= 2 ? t("at_least_two") : String(r.answers) : t("search_incomplete", { n: Math.min(r.answers, 2) })],
    ...(r.engine === "dfs" ? [] : [[t("winner"), r.winner === "plain" ? t("plain_sat") : r.winner === "cubes" ? t("cube_split") : r.winner === "coop" ? t("coop_sat") : "—"]]),
    [t("elapsed"), `${(r.wall_ms / 1000).toFixed(3)} s`],
    [t("workers"), r.threads],
    ...(r.engine === "dfs" ? [
      [t("direction"), r.direction ?? "—"],
      [t("steps"), r.steps ?? "—"],
    ] : [[t("cubes"), r.cubes]]),
    [t("engine"), r.engine === "dfs" ? "rowscan_dfs · Row-scan DFS (MIT)" : "cspuz_core fork · SAT cube-and-conquer (MIT)"],
  ]);
}

// ---------------------------------------------------------------- sudoku
function renderSudoku(r) {
  const n = r.size;
  const unique = r.solutions === "1";
  replaceBoard(r);

  let tone = "";
  const rating = shownRating(r.rating_hundredths);
  let label = `★${starsOf(rating)}(${rating.toFixed(2)})`;
  const notes = [];
  if (r.solutions === "2+") {
    tone = "bad"; label = t("multiple_short");
  } else if (r.solutions === "0") {
    tone = "bad"; label = t("none_short");
  } else {
    notes.push(`DP ${Math.round(r.dp_eff).toLocaleString()}`);
    if (r.solutions === "?") {
      tone = "warn";
      notes.push(t("uniqueness_stopped"));
    }
    if (r.unsolved > 0) {
      tone = "warn";
      notes.push(t("sudoku_remaining", { n: r.unsolved }));
    }
  }
  const showStars = unique || r.solutions === "?";
  verdict({
    starCount: showStars ? starsOf(rating) : null,
    label,
    sub: notes.join(" / "),
    tone,
    rating: showStars ? rating : null,
  });
  details([
    [t("board"), t("sudoku_board", { n, w: r.block_width, h: r.block_height })],
    [t("dp_techniques"), Math.round(r.dp).toLocaleString()],
    [t("unresolved"), t("cells", { n: r.unsolved })],
    [t("dp_adjusted"), Math.round(r.dp_eff).toLocaleString()],
    [t("solution_count"), r.solutions],
    [t("difficulty_model"), `v${r.difficulty_version ?? 1}`],
    [t("engine"), t("sudoku_engine")],
  ]);
}

// ---------------------------------------------------------------- slitherlink
function renderSlither(r) {
  replaceBoard(r);

  let tone = "";
  let starCount = null;
  let label;
  const notes = [];
  if (r.solutions === "0") {
    tone = "bad"; label = t("none_short");
  } else if (r.solutions === "2+") {
    tone = "bad"; label = t("multiple_short");
  } else {
    starCount = starsOf(shownRating(r.rating_hundredths));
    label = `★${starCount}(${shownRating(r.rating_hundredths).toFixed(2)})`;
    notes.push(`DPN ${Math.round(r.dpn).toLocaleString()}(${r.band})`);
    if (r.solutions === "?") {
      tone = "warn";
      notes.push(t("uniqueness_stopped"));
    }
    if (r.status === "STOPPED") {
      tone = "warn";
      notes.push(t(filled(r, "partial_solution")));
    }
  }
  verdict({
    starCount,
    label,
    sub: notes.join(" / "),
    tone,
    rating: starCount != null ? shownRating(r.rating_hundredths) : null,
  });
  details([
    [t("board"), `${r.cols}×${r.rows}`],
    [t("dp_raw"), r.dp.toLocaleString()],
    [t("dpn_normalized"), Math.round(r.dpn).toLocaleString()],
    [t("band"), r.band],
    [t("solver_status"), r.status],
    [t("solution_count"), r.solutions],
    [t("difficulty_model"), `v${r.difficulty_version ?? 1}`],
    [t("engine"), "slitherlink-kit"],
  ]);
}

// ---------------------------------------------------------------- yajilin
function renderYajilin(r) {
  renderSteps(r);

  let tone = "";
  let starCount = null;
  let label;
  const notes = [];
  const rated = r.rating_hundredths != null;
  if (r.solutions === "0") {
    tone = "bad"; label = t("none_short");
  } else if (r.solutions === "2+") {
    tone = "bad"; label = t("multiple_short");
  } else {
    const rating = rated ? shownRating(r.rating_hundredths) : null;
    starCount = rating != null ? starsOf(rating) : null;
    // 答えと解の数が先に届く。難易度はそのあと、人が使う手筋で解き直して測る。
    const waiting = r.rating_pending || r.rating_stopped;
    label = rating != null ? `★${starCount}(${rating.toFixed(2)})`
      : r.solutions === "1" && (waiting || r.rating_skipped) ? t("unique_solution") : t("unrated");
    if (waiting) notes.push(t(r.rating_pending ? "rating_measuring" : "rating_stopped"));
    else if (rated) notes.push(`${hardestTechnique(yajilinLevelLabel(r.level))}(${r.band})`);
    else if (r.rating_skipped) notes.push(t("yajilin_too_large"));
    if (r.solutions === "?") {
      tone = "warn";
      notes.push(t("uniqueness_stopped"));
    }
    if (r.status === "STOPPED") {
      tone = "warn";
      notes.push(t(filled(r, "partial_solution")));
    }
  }
  verdict({
    starCount,
    label,
    sub: notes.join(" / "),
    tone,
    rating: starCount != null ? shownRating(r.rating_hundredths) : null,
  });
  details([
    [t("board"), `${r.cols}×${r.rows}`],
    [t("hardest_technique_label"), rated ? yajilinLevelLabel(r.level) : "—"],
    [t("score"), rated ? r.dp.toLocaleString() : "—"],
    [t("band"), r.band || "—"],
    [t("solver_status"), r.status],
    [t("solution_count"), r.solutions],
    [t("difficulty_model"), `v${r.difficulty_version ?? 1}`],
    [t("engine"), "yajilin-kit"],
  ]);
}

/** 判定の下に出す「最高手筋: 〇〇」。手筋で解けなかったときは、そのことだけを出す。 */
function hardestTechnique(label) {
  if (label === t("techniques_incomplete") || label === t("unknown")) return label;
  return t("hardest_technique", { name: label });
}

/** 手順の 1 手の名前。手筋の種類(yajilin-kit の STEP_*)ごとに付ける。 */
function yajilinStepName(step) {
  return t(`yajilin_step_${step.kind}`);
}

// キットが記録する理由は日本語の名前。英語の画面ではこの表で読み替える(無いものは日本語のまま出す)。
const YAJILIN_REASONS_EN = {
  "黒の周りの白": "Loop cells around a shaded cell",
  "2択の黒が確定": "One of two candidates is shaded",
  "0の白": "No shaded cells for a 0",
  "黒マスもうあるの白": "All shaded cells already placed",
  "ヒント引き算による0の白": "Subtracting clues leaves 0",
  "ヒント引き算&黒マスもうあるの白": "Subtracting clues, all shaded cells placed",
  "1つ飛ばしの黒": "Shaded on every other cell",
  "2n in nの白(手前)": "2n in n (near side)",
  "2n in nの白(奥)": "2n in n (far side)",
  "線端のばし": "Extending a line end",
  "小ループ禁": "No small loop",
  "小ループ禁による線延長": "Extending a line to avoid a small loop",
  "線確定": "Forced line",
  "シンプルループ手筋": "Simple-loop pattern",
  "通れずの黒": "Shaded because the loop cannot pass",
  "小ループ禁止の黒": "Shaded to avoid a small loop",
  "出口の手筋": "Exit pattern",
  "小ループ禁止の白": "Loop cell to avoid a small loop",
  "分岐禁の白": "Loop cell because the line cannot branch",
  "行の本数定理による黒確定": "Row line count: shaded",
  "行の本数定理による白確定": "Row line count: loop cell",
  "行の本数定理による線確定": "Row line count: line",
  "行の本数定理による2マス白確定": "Row line count: two loop cells",
  "行の大域小ループ禁による2マス白確定": "Row loop closure: two loop cells",
  "列の本数定理による黒確定": "Column line count: shaded",
  "列の本数定理による白確定": "Column line count: loop cell",
  "列の本数定理による線確定": "Column line count: line",
  "列の本数定理による2マス白確定": "Column line count: two loop cells",
  "列の大域小ループ禁による2マス白確定": "Column loop closure: two loop cells",
  "本数定理による見えない壁": "Invisible wall from line counts",
  "大域小ループ禁による見えない壁": "Invisible wall from loop closure",
  "カット偶奇による線確定": "Cut parity: line",
  "仮置きによる矛盾": "Assumption leads to a contradiction",
  "いずれの色にしても確定": "True either way",
  "線先読みによる矛盾": "Line assumption leads to a contradiction",
  "輪が閉じたあとの黒": "Shaded once the loop has closed",
  "辺の手筋": "Edge pattern",
  "禁止形": "Forbidden shape",
  "矢印の勘定": "Counting along an arrow",
  "壁際定理": "Wall theorem",
  "nn の手筋": "n-n pattern",
  "分割充填": "Split and fill",
  "偶奇": "Parity",
  "大域小ループ禁": "Global loop closure",
  "分断禁の白": "Loop cell to keep the loop connected",
  "市松": "Checkerboard",
  "2 択の片方が矛盾": "One of two choices fails",
  "どちらにしても": "True for both choices",
  "黒の置き方の場合分け（1 通りに決まる）": "Cases of shaded placement (only one works)",
  "黒の置き方の場合分け（どちらにしても）": "Cases of shaded placement (true in every case)",
  "短い仮定（黒）": "Short assumption (shaded)",
  "短い仮定（白）": "Short assumption (loop cell)",
  "短い仮定（線）": "Short assumption (line)",
  "短い仮定（線なし）": "Short assumption (no line)",
  "連立の偶奇": "Simultaneous parity",
  "大域小ループ禁（隘路）": "Global loop closure (bottleneck)",
  "通り方の場合分け（1 通りに決まる）": "Cases of how the loop passes (only one works)",
  "通り方の場合分け（どちらにしても）": "Cases of how the loop passes (true in every case)",
  "偶奇による上限": "Upper bound from parity",
};

function yajilinStepDescription(step) {
  if (!step) return t("yajilin_step_start");
  const ja = currentLang() === "ja";
  const reasons = step.reasons.map(reason => ja ? reason : YAJILIN_REASONS_EN[reason] ?? reason);
  const marks = [
    ["yajilin_fix_black", step.blacks.length],
    ["yajilin_fix_white", step.whites.length],
    ["yajilin_fix_line", step.hlines.length + step.vlines.length],
    ["yajilin_fix_bar", step.hbars.length + step.vbars.length],
  ].filter(([, count]) => count).map(([key, count]) => t(key, { n: count }));
  return t(reasons.length ? "yajilin_step_text" : "yajilin_step_text_plain",
    { reasons: reasons.join(t("yajilin_list_sep")), marks: marks.join(t("yajilin_list_sep")) });
}

/** ヤジリンの手筋の段階(yajilin-kit の human_level)。解くのに要ったいちばん上の段階を見せる。 */
function yajilinLevelLabel(level) {
  return (
    {
      1: t("basic"),
      2: t("yajilin_edge_wall"),
      3: t("yajilin_parity"),
      4: t("yajilin_loop_bottleneck"),
      5: t("yajilin_arrow_counts"),
      6: t("yajilin_forbidden_counts"),
      7: t("yajilin_case_analysis"),
      8: t("yajilin_short_assumption"),
      9: t("assumptions"),
      10: t("techniques_incomplete"),
    }[level] ?? t("unknown")
  );
}


/** ぬりかべ。数字はシマの大きさ、黒はかべ、白い点は確定したシマのマス。 */
function renderNurikabe(r) {
  replaceBoard(r);

  let tone = "";
  let starCount = null;
  let label;
  const notes = [];
  if (r.solutions === "0") {
    tone = "bad"; label = t("none_short");
  } else if (r.solutions === "2+") {
    tone = "bad"; label = t("multiple_short");
  } else {
    const rating = r.rating_hundredths != null ? shownRating(r.rating_hundredths) : null;
    starCount = rating != null ? starsOf(rating) : null;
    label = rating != null ? `★${starCount}(${rating.toFixed(2)})` : t("unrated");
    notes.push(hardestTechnique(nurikabeLevelLabel(r.level)));
    if (r.solutions === "?") {
      tone = "warn";
      notes.push(t("uniqueness_stopped"));
    }
    if (r.status === "STOPPED") {
      tone = "warn";
      notes.push(t(filled(r, "remaining_cells"), { n: r.unknown }));
    }
  }
  verdict({
    starCount,
    label,
    sub: notes.join(" / "),
    tone,
    rating: starCount != null ? shownRating(r.rating_hundredths) : null,
  });
  details([
    [t("board"), `${r.cols}×${r.rows}`],
    [t("hardest_technique_label"), nurikabeLevelLabel(r.level)],
    [t("within_level"), (r.dp % 1_000_000).toLocaleString()],
    ...(r.lattice_slack != null ? [[t("lattice_slack"), String(r.lattice_slack)]] : []),
    ...(r.lattice_cells > 0 ? [[t("lattice_cells"), String(r.lattice_cells)]] : []),
    ...(r.wall_count_slack != null ? [[t("wall_count_slack"), String(r.wall_count_slack)]] : []),
    ...(r.wall_count_cells > 0 ? [[t("wall_count_cells"), String(r.wall_count_cells)]] : []),
    ...(r.split_branches > 0 ? [[t("split_branches"), String(r.split_branches)]] : []),
    [t("solver_status"), r.status],
    [t("solution_count"), r.solutions],
    [t("difficulty_model"), `v${r.difficulty_version ?? 1}`],
    [t("engine"), "nurikabe-kit"],
  ]);
}

/**
 * 美術館。かべは灰色、数字はその上に、照明は電球色の丸。
 *
 * **照らされているかは薄い塗りで示す。** 状態としては持っていない派生量だが、
 * 「まだ暗いのはどこか」が見えないと、途中まで解けた盤面を読めない。
 */
function renderAkari(r) {
  replaceBoard(r);

  let tone = "";
  let starCount = null;
  let label;
  const notes = [];
  if (r.solutions === "0") {
    tone = "bad"; label = t("none_short");
  } else if (r.solutions === "2+") {
    tone = "bad"; label = t("multiple_short");
  } else {
    const rating = r.rating_hundredths != null ? shownRating(r.rating_hundredths) : null;
    starCount = rating != null ? starsOf(rating) : null;
    label = rating != null ? `★${starCount}(${rating.toFixed(2)})` : t("unrated");
    notes.push(hardestTechnique(akariLevelLabel(r.level)));
    if (r.solutions === "?") {
      tone = "warn";
      notes.push(t("uniqueness_stopped"));
    }
    if (r.status === "STOPPED") {
      tone = "warn";
      notes.push(t(filled(r, "remaining_cells"), { n: r.unknown }));
    }
  }
  verdict({
    starCount,
    label,
    sub: notes.join(" / "),
    tone,
    rating: starCount != null ? shownRating(r.rating_hundredths) : null,
  });
  details([
    [t("board"), `${r.cols}×${r.rows}`],
    [t("hardest_technique_label"), akariLevelLabel(r.level)],
    [t("within_level"), (r.dp % 1_000_000).toLocaleString()],
    [t("solver_status"), r.status],
    [t("solution_count"), r.solutions],
    [t("difficulty_model"), `v${r.difficulty_version ?? 1}`],
    [t("engine"), "akari-kit"],
  ]);
}

/** ましゅ。白丸は輪郭だけ、黒丸は塗り、ループはヤジリンと同じ青。 */
function renderMasyu(r) {
  replaceBoard(r);

  let tone = "";
  let starCount = null;
  let label;
  const notes = [];
  if (r.solutions === "0") {
    tone = "bad"; label = t("none_short");
  } else if (r.solutions === "2+") {
    tone = "bad"; label = t("multiple_short");
  } else {
    const rating = r.rating_hundredths != null ? shownRating(r.rating_hundredths) : null;
    starCount = rating != null ? starsOf(rating) : null;
    label = rating != null ? `★${starCount}(${rating.toFixed(2)})` : t("unrated");
    notes.push(hardestTechnique(masyuLevelLabel(r.level)));
    if (r.solutions === "?") {
      tone = "warn";
      notes.push(t("uniqueness_stopped"));
    }
    if (r.status === "STOPPED") {
      tone = "warn";
      notes.push(t(filled(r, "remaining_edges"), { n: r.unknown }));
    }
  }
  verdict({
    starCount,
    label,
    sub: notes.join(" / "),
    tone,
    rating: starCount != null ? shownRating(r.rating_hundredths) : null,
  });
  details([
    [t("board"), `${r.cols}×${r.rows}`],
    [t("hardest_technique_label"), masyuLevelLabel(r.level)],
    [t("within_level"), (r.dp % 1_000_000).toLocaleString()],
    [t("solver_status"), r.status],
    [t("solution_count"), r.solutions],
    [t("difficulty_model"), `v${r.difficulty_version ?? 1}`],
    [t("engine"), "masyu-kit"],
  ]);
}

function hashiTopTechnique(technique) {
  if (!technique) return null;
  const { code, label } = technique;
  if (currentLang() === "ja") return label;
  // 1M00 は、AB 原理を根拠にした連鎖のときだけ名前が変わる。
  const key = `hashi_tech_${code.split("-")[0]}${label.startsWith("AB原理から最低本数の連鎖") ? "_ab" : ""}`;
  if (!Object.hasOwn(I18N, key)) return label;
  return t(key) + (label.includes("（交差考慮）") ? t("hashi_crossings") : "");
}

function renderHashi(r) {
  renderSteps(r);
  let tone = "";
  let label;
  let rating = null;
  const notes = [];
  const top = hashiTopTechnique(r.top_technique);
  if (r.solutions === "0") {
    tone = "bad"; label = t("none_short");
  } else if (r.solutions === "2+") {
    tone = "bad"; label = t("multiple_short");
  } else if (r.solutions === "?") {
    tone = "warn"; label = t("unrated");
    notes.push(t("uniqueness_stopped"));
  } else if (r.rating_pending || r.rating_stopped) {
    label = t("unique_solution");
    notes.push(t(r.rating_pending ? "rating_measuring" : "rating_stopped"));
  } else {
    rating = r.rating_hundredths != null ? shownRating(r.rating_hundredths) : null;
    label = rating != null ? `★${starsOf(rating)}(${rating.toFixed(2)})` : t("unrated");
    if (top) notes.push(hardestTechnique(top));
  }
  verdict({ starCount: rating != null ? starsOf(rating) : null, label, sub: notes.join(" / "), tone, rating });
  details([
    [t("board"), `${r.cols}×${r.rows}`],
    [t("hardest_technique_label"), top ?? "—"],
    [t("hashi_step_count"), r.step_count ?? "—"],
    [t("hashi_solver_stars"), r.hashi_solver_stars == null ? "—" : `★${r.hashi_solver_stars.toFixed(1)}`],
    [t("hashi_solver_lookahead_stars"), r.hashi_solver_lookahead_stars == null ? "—" : `★${r.hashi_solver_lookahead_stars.toFixed(1)}`],
    [t("solution_count"), r.solutions],
    [t("difficulty_model"), `v${r.difficulty_version ?? 1}`],
    [t("engine"), "hashi-kit"],
  ]);
}

function starbattleTopTechnique(technique) {
  return technique ? t(`sb_tech_${technique.id ?? technique.technique}`) : null;
}

function renderStarbattle(r) {
  renderSteps(r);
  let tone = "";
  let label;
  let rating = null;
  const notes = [];
  const top = starbattleTopTechnique(r.top_technique);
  if (r.solutions === "0") {
    tone = "bad"; label = t("none_short");
  } else if (r.solutions === "2+") {
    tone = "bad"; label = t("multiple_short");
  } else if (r.solutions === "?") {
    tone = "warn"; label = t("unrated");
    notes.push(t("uniqueness_stopped"));
  } else if (r.rating_pending || r.rating_stopped) {
    label = t("unique_solution");
    notes.push(t(r.rating_pending ? "rating_measuring" : "rating_stopped"));
  } else {
    rating = r.rating_hundredths != null ? shownRating(r.rating_hundredths) : null;
    label = rating != null ? `★${starsOf(rating)}(${rating.toFixed(2)})` : t("unrated");
    if (top) notes.push(hardestTechnique(top));
    if (r.unsolved > 0) notes.push(t("sb_remaining", { n: r.unsolved }));
  }
  verdict({ starCount: rating != null ? starsOf(rating) : null, label, sub: notes.join(" / "), tone, rating });
  details([
    [t("board"), `${r.cols}×${r.rows}`],
    [t("sb_star_count"), r.star_count],
    [t("hardest_technique_label"), top ?? "—"],
    [t("sb_step_count"), r.step_count ?? "—"],
    [t("solution_count"), r.solutions],
    [t("difficulty_model"), `v${r.difficulty_version ?? 1}`],
    [t("engine"), "starbattle-kit"],
  ]);
}

function nurimisakiTechnique(technique) {
  if (!technique) return null;
  return lastResult.techniques?.find(info => info.id === (technique.id ?? technique.technique)) ?? technique;
}

function nurimisakiTopTechnique(technique) {
  return nurimisakiTechnique(technique)?.[`name_${currentLang()}`] ?? null;
}

function renderLits(r) { renderNurimisaki(r); }

function renderDbchoco(r) { renderNurimisaki(r); }

function renderShikaku(r) { renderNurimisaki(r); }

function renderShakashaka(r) { renderNurimisaki(r); }

function renderNurimisaki(r) {
  renderSteps(r);
  let tone = "";
  let label;
  let rating = null;
  const notes = [];
  const top = nurimisakiTopTechnique(r.top_technique);
  if (r.solutions === "0") {
    tone = "bad"; label = t("none_short");
  } else if (r.solutions === "2+") {
    tone = "bad"; label = t("multiple_short");
  } else if (r.solutions === "?") {
    tone = "warn"; label = t("unrated");
    notes.push(t("uniqueness_stopped"));
  } else if (r.rating_pending || r.rating_stopped) {
    label = t("unique_solution");
    notes.push(t(r.rating_pending ? "rating_measuring" : "rating_stopped"));
  } else {
    rating = r.rating_hundredths != null ? shownRating(r.rating_hundredths) : null;
    label = rating != null ? `★${starsOf(rating)}(${rating.toFixed(2)})` : t("unrated");
    if (r.steps_pending) notes.push(t("steps_measuring"));
    else if (r.unsolved > 0) notes.push(t(r.kind === "shikaku" ? "shikaku_remaining" : r.kind === "dbchoco" ? "dbchoco_remaining" : "nurimisaki_remaining", { n: r.unsolved }));
    else if (top) notes.push(hardestTechnique(top));
  }
  verdict({ starCount: rating != null ? starsOf(rating) : null, label, sub: notes.join(" / "), tone, rating });
  details([
    [t("board"), `${r.cols}×${r.rows}`],
    [t(r.kind === "lits" ? "lits_rooms" : r.kind === "shakashaka" ? "shakashaka_clues" : ["dbchoco", "shikaku"].includes(r.kind) ? "dbchoco_clues" : "nurimisaki_circle_count"), r.kind === "lits" ? new Set(r.rooms).size : r.kind === "shikaku" ? r.numbers.length : r.clues.filter(clue => clue >= (r.kind === "shakashaka" ? -1 : 0)).length],
    [t("hardest_technique_label"), top ?? "—"],
    [t("nurimisaki_tier"), r.tier ?? "—"],
    [t("sb_step_count"), r.step_count ?? "—"],
    [t("solution_count"), r.solutions],
    [t("difficulty_model"), `v${r.difficulty_version ?? 1}`],
    [t("engine"), r.kind + "-kit"],
  ]);
}

/**
 * へやわけ。黒マスは塗り、白と確定したマスは点、部屋の境界は太線。
 */
function renderSteps(r) {
  if (stepBox.hidden) replaceBoard(r);
  else {
    renderStepTypes(r.steps, r.kind);
    renderStep();
  }
}

function renderHeyawake(r) {
  renderSteps(r);

  let tone = "";
  let starCount = null;
  let label;
  const notes = [];
  const top = heyawakeTopTechnique(r.top_technique);
  if (r.solutions === "0") {
    tone = "bad"; label = t("none_short");
  } else if (r.solutions === "2+") {
    tone = "bad"; label = t("multiple_short");
  } else if (r.rating_pending || r.rating_stopped) {
    // 答えと解の数だけが先に届いた状態(唯一解で、盤面は完成している)
    label = t("unique_solution");
    notes.push(t(r.rating_pending ? "rating_measuring" : "rating_stopped"));
  } else {
    const rating = r.rating_hundredths != null ? shownRating(r.rating_hundredths) : null;
    starCount = rating != null ? starsOf(rating) : null;
    label = rating != null ? `★${starCount}(${rating.toFixed(2)})` : t("unrated");
    if (top) notes.push(hardestTechnique(top));
    if (r.solutions === "?") {
      tone = "warn";
      notes.push(t("uniqueness_stopped"));
    }
    if (r.status === "STOPPED") {
      tone = "warn";
      notes.push(t(filled(r, "remaining_cells"), { n: r.unknown }));
    }
  }
  verdict({
    starCount,
    label,
    sub: notes.join(" / "),
    tone,
    rating: starCount != null ? shownRating(r.rating_hundredths) : null,
  });
  details([
    [t("board"), `${r.cols}×${r.rows}`],
    ...(top ? [[t("hardest_technique_label"), top]] : []),
    [t("solver_status"), r.status],
    [t("solution_count"), r.solutions],
    [t("difficulty_model"), `v${r.difficulty_version ?? 1}`],
    [t("engine"), "heyawake-kit"],
  ]);
}

function heyawakeTopTechnique(technique) {
  if (!technique) return null;
  const { level, key, extent } = technique;
  return t("hw_top_level", { level, name: t(`hw_top_${key}`, { n: extent }) });
}

function stepDescription(step) {
  if (!step) return t("hw_step_start");
  let key = step.key;
  if (key === "basic") key += `_${step.rule}`;
  if (key === "either_way" && step.assume.length) key += "_reduced";
  return t(`hw_explain_${key}`, { n: step.rounds ?? step.extent });
}

function hashiStepDescription(step) {
  if (!step) return t("hashi_step_start");
  const parts = [];
  const count = step.bridges.reduce((n, bridge) => n + bridge[4], 0);
  if (count) parts.push(t("hashi_step_draw", { n: count }));
  if (step.blocked.length) parts.push(t("hashi_step_block", { n: step.blocked.length }));
  if (!parts.length) parts.push(t("hashi_step_mark"));
  if (step.stars_hundredths != null) {
    const stars = (Math.floor((step.stars_hundredths + 50) / 10) / 10).toFixed(1);
    parts.push(t("hashi_step_stars", { stars }));
  }
  if (step.trial?.rows.length) {
    const [start, ...rest] = step.trial.rows;
    const assumptions = [];
    if (start.bridges.length) assumptions.push(t("hashi_step_assume_draw"));
    if (start.blocked.length) assumptions.push(t("hashi_step_assume_block"));
    const names = [assumptions.join(" / ") || hashiTopTechnique(start)];
    const rows = rest.filter(row => row.kind !== "excluded");
    const terminal = step.trial.terminal;
    if (terminal && rows.at(-1)?.code === terminal.code) rows.pop();
    names.push(...rows.map(hashiTopTechnique));
    if (terminal) names.push(hashiTopTechnique(terminal));
    if (names.length > 8) names.splice(4, names.length - 7, "…");
    parts.push(t("hashi_step_trial", { flow: names.join(" → ") }));
  }
  return currentLang() === "ja" ? parts.join("。") + "。" : parts.join(". ") + ".";
}

function starbattleStepDescription(step) {
  if (!step) return t("sb_step_start");
  const parts = [];
  if (step.assumed) parts.push(t(step.assumed.star ? "sb_assume_star" : "sb_assume_cross"));
  parts.push(t(`sb_tech_${step.technique}_text`));
  const key = step.stars.length && step.crosses.length ? "sb_place_both"
    : step.stars.length ? "sb_place_stars" : "sb_place_crosses";
  parts.push(t(key, { stars: step.stars.length, crosses: step.crosses.length }));
  return parts.join(" ");
}

function nurimisakiStepDescription(step) {
  if (!step) return t("nurimisaki_step_start");
  const info = nurimisakiTechnique(step);
  const black = step.black.length, white = step.white.length;
  const key = black && white ? "nurimisaki_fix_both" : black
    ? black === 1 ? "nurimisaki_fix_one_black" : "nurimisaki_fix_black"
    : white === 1 ? "nurimisaki_fix_one_white" : "nurimisaki_fix_white";
  const parts = [info[`text_${currentLang()}`]];
  if (step.rounds && step.end && step.assumed.length) {
    // A read: the dashed cells are tried in the colour that fails.
    const what = t(step.assumed.length > 1 ? "nurimisaki_read_pair"
      : step.assumed[0].black ? "nurimisaki_read_black" : "nurimisaki_read_white");
    const frame = step.rounds > 1 ? "nurimisaki_read_rounds"
      : step.chain.length ? "nurimisaki_read_next" : "nurimisaki_read_now";
    parts.push(t(frame, { what, n: step.rounds, end: t(`nurimisaki_end_${step.end}`) }));
  } else if (step.assumed.length) {
    const assumed = step.assumed[0];
    const what = t(assumed.black ? "nurimisaki_read_black" : "nurimisaki_read_white");
    // A refuted colour fixes only the assumed cell; otherwise both colours agree on the cells fixed.
    const refuted = black + white === 1 && (step.black[0] ?? step.white[0]) === assumed.cell;
    if (step.technique === "case_split") {
      parts.push(t("nurimisaki_case_split", { what, cases: step.cases, depth: step.depth }));
    } else if (!refuted) parts.push(t("nurimisaki_assume"));
    else if (step.depth === 1 && step.end) {
      parts.push(t("nurimisaki_trial_end", { what, end: t(`nurimisaki_end_${step.end}`) }));
    } else parts.push(t("nurimisaki_nested_end", { what }));
  }
  parts.push(t(key, { black, white }));
  return parts.join(" ");
}

function renderStepTypes(steps, kind) {
  const hashi = kind === "hashi";
  const starbattle = kind === "star_battle";
  const nurimisaki = ["nurimisaki", "shakashaka", "lits", "dbchoco", "shikaku"].includes(kind);
  const yajilin = kind === "yajilin";
  const technique = yajilin ? yajilinStepName : nurimisaki ? nurimisakiTopTechnique : starbattle ? starbattleTopTechnique : hashi ? hashiTopTechnique : heyawakeTopTechnique;
  const level = step => yajilin ? step.kind : starbattle || nurimisaki ? step.rank : hashi ? step.stars_hundredths ?? 0 : step.level;
  const groups = new Map();
  for (const [i, step] of steps.entries()) {
    const key = yajilin ? step.kind : starbattle || nurimisaki ? step.technique : hashi ? step.label : `${step.level}/${step.key}/${step.extent}`;
    if (!groups.has(key)) groups.set(key, { step, positions: [] });
    const group = groups.get(key);
    if (hashi && level(step) < level(group.step)) group.step = step;
    group.positions.push(i + 1);
  }
  const sorted = [...groups.values()].sort((a, b) =>
    level(a.step) - level(b.step) || technique(a.step).localeCompare(technique(b.step), currentLang()));
  $("hw-step-types").replaceChildren(...sorted.map(({ step, positions }) => {
    const button = document.createElement("button");
    button.type = "button";
    button.textContent = `${technique(step)} ×${positions.length}`;
    button.addEventListener("click", () => {
      const next = activeStepType === button ? positions.indexOf(stepAt) + 1 : 0;
      goToStep(positions[next] ?? positions[0]);
      activeStepType = button;
    });
    return button;
  }));
}

function renderStep() {
  if (stepBox.hidden) return;
  if (!stepBox.open) {
    replaceBoard(lastResult);
    return;
  }
  const steps = lastResult.steps;
  const step = steps[stepAt - 1];
  const position = t(["star_battle", "nurimisaki", "shakashaka", "lits", "dbchoco", "shikaku"].includes(lastResult.kind) ? "sb_step_position" : "hw_step_position", { at: stepAt, total: steps.length });
  const hashi = lastResult.kind === "hashi";
  const starbattle = lastResult.kind === "star_battle";
  const nurimisaki = ["nurimisaki", "shakashaka", "lits", "dbchoco", "shikaku"].includes(lastResult.kind);
  const yajilin = lastResult.kind === "yajilin";
  const name = step ? (yajilin ? yajilinStepName(step) : nurimisaki ? nurimisakiTopTechnique(step) : starbattle ? starbattleTopTechnique(step) : hashi ? hashiTopTechnique(step) : heyawakeTopTechnique(step)) : hashi || starbattle || nurimisaki || yajilin ? t("problem") : "";
  $("hw-step-heading").textContent = name ? `${position}　${name}` : position;
  $("hw-step-description").textContent = yajilin ? yajilinStepDescription(step) : lastResult.kind === "lits" ? litsStepDescription(step) : lastResult.kind === "shikaku" ? shikakuStepDescription(step) : lastResult.kind === "dbchoco" ? dbchocoStepDescription(step) : lastResult.kind === "shakashaka" ? shakashakaStepDescription(step) : nurimisaki ? nurimisakiStepDescription(step) : starbattle ? starbattleStepDescription(step) : hashi ? hashiStepDescription(step) : stepDescription(step);
  renderDbchocoShapes(lastResult.kind === "dbchoco" ? step?.shapes : null);
  stepRange.max = steps.length;
  stepRange.value = stepAt;
  stepRange.setAttribute("aria-valuetext", position);
  $("hw-step-first").disabled = $("hw-step-back").disabled = stepAt === 0;
  $("hw-step-last").disabled = $("hw-step-next").disabled = stepAt === steps.length;
  replaceBoard(lastResult, stepAt);
}

function goToStep(at, basicsFrom) {
  stepAt = at;
  recentFrom = basicsFrom;
  activeStepType = undefined;
  renderStep();
}

function isBasicStep(step) {
  return lastResult.kind === "heyawake" ? step.level === 1 : step.basic;
}

function moveStep(direction, isBasic = isBasicStep) {
  const steps = lastResult.steps;
  let next = stepAt + direction;
  if (next < 0 || next > steps.length) return;
  if (!groupBasics.checked) {
    goToStep(next);
    return;
  }
  while (next > 0 && next < steps.length && isBasic(steps[next - 1])) next += direction;
  let from = stepAt;
  if (direction < 0) {
    from = next - 1;
    while (from > 0 && isBasic(steps[from - 1])) from--;
  }
  goToStep(next, from);
}

stepBox.addEventListener("toggle", () => {
  if (stepBox.hidden) return;
  if (stepBox.open) goToStep(0);
  else renderStep();
});
$("hw-step-first").addEventListener("click", () => goToStep(0));
$("hw-step-back").addEventListener("click", () => moveStep(-1));
$("hw-step-next").addEventListener("click", () => moveStep(1));
$("hw-step-last").addEventListener("click", () => goToStep(lastResult.steps.length));
stepRange.addEventListener("input", () => goToStep(stepRange.valueAsNumber));
groupBasics.addEventListener("change", () => goToStep(stepAt));
document.addEventListener("keydown", event => {
  if (stepBox.hidden || !stepBox.open || event.defaultPrevented || event.altKey || event.metaKey ||
      event.ctrlKey || event.shiftKey || event.target.closest?.("input, textarea, select, [contenteditable]")) return;
  if (event.key === "ArrowLeft" || event.key === "ArrowRight") {
    event.preventDefault();
    moveStep(event.key === "ArrowLeft" ? -1 : 1);
  }
});

function masyuLevelLabel(level) {
  return (
    {
      1: t("circle_degree"),
      2: t("white_turns"),
      3: t("connectivity_parity"),
      4: t("circle_cases"),
      5: t("shallow"),
      6: t("nested"),
      7: t("techniques_incomplete"),
    }[level] ?? t("unknown")
  );
}

function akariLevelLabel(level) {
  return (
    {
      1: t("clues_lamps"),
      2: t("rescue"),
      3: t("placement_contradiction"),
      4: t("clue_cases"),
      5: t("lighting_cases"),
      6: t("shallow"),
      7: t("nested"),
      8: t("techniques_incomplete"),
    }[level] ?? t("unknown")
  );
}

/**
 * ぬりかべの難易度も「解くのに要った読みの段階」が主軸。
 * 生スコアは同じ段階の中の順序でしかないので、詳細側に回す。
 */
function nurikabeLevelLabel(level) {
  return (
    {
      1: t("around_clues"),
      2: t("counting"),
      3: t("connectivity"),
      4: t("shapes_or_lattice"),
      5: t("shallow"),
      6: t("nested"),
      7: t("nested_deep"),
      8: t("techniques_incomplete"),
    }[level] ?? t("unknown")
  );
}

function shakashakaStepDescription(step) {
  if (!step) return t("shakashaka_start");
  const parts = [nurimisakiTechnique(step)?.[`text_${currentLang()}`]];
  const n = step.triangles.length, m = step.white.length, k = step.shaded.length;
  if (n || m) parts.push(t(n && m ? "shakashaka_both" : n ? "shakashaka_triangles" : "shakashaka_white", { n, m, triangle: n === 1 ? "triangle" : "triangles", white: m === 1 ? "white cell" : "white cells" }));
  if (k) parts.push(t("shakashaka_shaded", { k, cell: k === 1 ? "cell" : "cells" }));
  if (step.assumed) parts.push(step.rounds ? t("shakashaka_read", { n: step.rounds, round: step.rounds === 1 ? "round" : "rounds" }) : t("shakashaka_trial"));
  return parts.filter(Boolean).join(" ");
}

function litsStepDescription(step) {
  if (!step) return t("nurimisaki_step_start");
  const info = nurimisakiTechnique(step);
  const black = step.black.length, white = step.white.length;
  const key = black && white ? "nurimisaki_fix_both" : black
    ? black === 1 ? "nurimisaki_fix_one_black" : "nurimisaki_fix_black"
    : white === 1 ? "nurimisaki_fix_one_white" : "nurimisaki_fix_white";
  const parts = [info?.[`text_${currentLang()}`], t(key, { black, white })];
  if (step.rounds != null) parts.push(t("lits_read", { n: step.rounds, round: step.rounds === 1 ? "round" : "rounds" }));
  else if (step.assumed.length) parts.push(t("lits_trial"));
  return parts.filter(Boolean).join(" ");
}

function shikakuStepDescription(step) {
  if (!step) return t("shikaku_start");
  const info = nurimisakiTechnique(step);
  const parts = [info?.[`text_${currentLang()}`]];
  const n = step.cells.length, m = step.rects.length;
  if (n) parts.push(t(n === 1 ? "shikaku_fix_one" : "shikaku_fix", { n }));
  if (m) parts.push(t(m === 1 ? "shikaku_rect_one" : "shikaku_rect", { m }));
  if (step.rounds != null) parts.push(t("shikaku_read", { n: step.rounds, round: step.rounds === 1 ? "round" : "rounds" }));
  else if (step.assumed.length) parts.push(t("shikaku_trial"));
  return parts.filter(Boolean).join(" ");
}

function dbchocoStepDescription(step) {
  if (!step) return t("dbchoco_start");
  const parts = [nurimisakiTechnique(step)?.[`text_${currentLang()}`]];
  const n = step.wall.length, m = step.open.length;
  if (n || m) parts.push(t(n && m ? "dbchoco_fix_both" : n ? "dbchoco_fix_wall" : "dbchoco_fix_open", {
    n, m, wall: n === 1 ? "wall" : "walls", pair: m === 1 ? "pair" : "pairs",
  }));
  if (step.technique === "long_read") {
    if (step.proof_reused) parts.push(t("dbchoco_long_reused"));
    else {
      if (step.assumed.length) parts.push(t("dbchoco_long_read"));
      if (step.search_nodes != null) parts.push(t("dbchoco_long_nodes", { n: step.search_nodes.toLocaleString(currentLang() === "ja" ? "ja-JP" : "en-US") }));
    }
    return parts.filter(Boolean).join(" ");
  }
  if (step.technique === "partner_moves" && step.candidates != null) {
    parts.push(t("dbchoco_moves", { m: step.candidates, move: step.candidates === 1 ? "way" : "ways" }));
    return parts.filter(Boolean).join(" ");
  }
  if (step.candidates != null) {
    const names = step.shapes.map(shape => shape[`name_${currentLang()}`] ?? t("dbchoco_shape", { n: shape.size }));
    parts.push(t(names.length ? "dbchoco_shapes" : step.shape_count == null ? "dbchoco_placements" : "dbchoco_shape_count", {
      names: names.join(currentLang() === "ja" ? "、" : ", "), n: step.shape_count, m: step.candidates,
      shape: step.shape_count === 1 ? "shape" : "shapes", placement: step.candidates === 1 ? "placement" : "placements",
    }));
  }
  if (step.partial) parts.push(t("dbchoco_partial"));
  if (step.rounds != null) parts.push(t("dbchoco_read", { n: step.rounds, round: step.rounds === 1 ? "round" : "rounds" }));
  else if (step.assumed.length) parts.push(t("dbchoco_trial"));
  return parts.filter(Boolean).join(" ");
}

function renderDbchocoShapes(shapes) {
  const box = $("hw-step-shapes");
  box.replaceChildren();
  box.hidden = !shapes?.length;
  for (const shape of shapes ?? []) {
    const size = 8;
    const width = (Math.max(...shape.cells.map(([x]) => x)) + 1) * size;
    const height = (Math.max(...shape.cells.map(([, y]) => y)) + 1) * size;
    const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
    svg.setAttribute("viewBox", `0 0 ${width} ${height}`);
    svg.setAttribute("width", width);
    svg.setAttribute("role", "img");
    svg.setAttribute("aria-label", shape[`name_${currentLang()}`] ?? t("dbchoco_shape", { n: shape.size }));
    for (const [x, y] of shape.cells) {
      const rect = document.createElementNS(svg.namespaceURI, "rect");
      for (const [key, value] of Object.entries({ x: x * size + .5, y: y * size + .5, width: size - 1, height: size - 1,
        fill: "var(--dbchoco-gray, #d6d6d6)", stroke: "var(--dbchoco-wall, #111)" })) rect.setAttribute(key, value);
      svg.append(rect);
    }
    box.append(svg);
  }
}
