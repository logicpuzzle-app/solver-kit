import { solveNumlin, isNumlinUrl } from "../numlin/core.js";
import { findDetour } from "../numlin/detour.js";
import { createWorker } from "./worker.js";
import { resolveEngine, resolveThreads } from "./options.js";
import { isKitUrl, cspuzKinds, supportedKind, cspuzQuery } from "./kinds.js";

let cspuzWorker = null;
let worker = null;
let serial = 0;
let active = null;

// stage: null for the count and the rating, "steps" or "more" for a longer run on a board already rated.
function solveInWorker(url, signal, onPartial, stage = null) {
  return new Promise(resolve => {
    let current;
    const id = ++serial;
    const finish = result => {
      signal.removeEventListener("abort", stop);
      if (current) {
        current.onmessage = null;
        current.onerror = null;
        current.onmessageerror = null;
      }
      resolve(result);
    };
    const discard = () => {
      current?.terminate();
      if (worker === current) worker = null;
    };
    const stop = () => {
      discard();
      finish({ status: "aborted", raw: {} });
    };
    try {
      current = worker ??= createWorker(new URL("../worker.js", import.meta.url));
      current.onmessage = ({ data }) => {
        if (data.id !== id) return;
        if (!data.ok) {
          if (data.errorKey) discard();
          finish({ status: data.errorKey && data.errorKey !== "error_dimensions" ? "error" : "invalid", error: data.error,
            errorKey: data.errorKey, raw: { error: data.error } });
          return;
        }
        if (data.partial) {
          // The answer and the solution count arrive first; the rating follows in the final message.
          try { onPartial?.({ status: "ok", raw: JSON.parse(data.json) }); } catch {}
          return;
        }
        try { finish({ status: "ok", raw: JSON.parse(data.json) }); }
        catch (error) { discard(); finish({ status: "error", error: String(error.message), raw: {} }); }
      };
      current.onerror = event => {
        event.preventDefault();
        discard();
        finish({ status: "error", error: event.message || "Worker failed to load", errorKey: "solver_failed", raw: {} });
      };
      current.onmessageerror = () => {
        discard();
        finish({ status: "error", error: "Worker message could not be read", raw: {} });
      };
      signal.addEventListener("abort", stop, { once: true });
      current.postMessage({ id, url, steps: stage === "steps", more: stage === "more" });
    } catch (error) {
      discard();
      finish({ status: "error", error: String(error.message || error), errorKey: "solver_failed", raw: {} });
    }
  });
}

// Kinds whose backend has variants: the same answer from another model or random seed, at another speed.
// No variant is the fastest on every board, so one worker runs each and the first result wins.
const CSPUZ_VARIANTS = new Map([["sendai", 2]]);

function solveCspuz(url, signal, kind) {
  return new Promise(resolve => {
    const id = ++serial;
    const racers = new Map(); // worker -> variant
    let failure = null;
    const release = worker => {
      worker.onmessage = null;
      worker.onerror = null;
      worker.onmessageerror = null;
      racers.delete(worker);
    };
    const discard = worker => {
      release(worker);
      worker.terminate();
      if (cspuzWorker === worker) cspuzWorker = null;
    };
    // The winner is idle again and stays for the next call; the others are still solving.
    const finish = (result, winner = null) => {
      signal.removeEventListener("abort", stop);
      if (winner) release(winner);
      for (const worker of [...racers.keys()]) discard(worker);
      if (winner) cspuzWorker ??= winner;
      resolve(result);
    };
    const stop = () => finish({ status: "aborted", raw: {} });
    // A failed racer leaves the others running; the first failure is reported when none is left.
    const fail = (worker, result, broken = true) => {
      failure ??= result;
      if (racers.size > 1) discard(worker);
      else if (broken) { discard(worker); finish(failure); }
      else finish(failure, worker);
    };
    try {
      const count = Math.max(1, Math.min(CSPUZ_VARIANTS.get(kind) ?? 1, globalThis.navigator?.hardwareConcurrency || 2));
      const message = { id, url: `https://puzz.link/p?${cspuzQuery(url, kind)}`, enumerate: cspuzKinds.get(kind)?.enumerable ?? false, max: 2 };
      signal.addEventListener("abort", stop, { once: true });
      for (let variant = 0; variant < count; variant++) {
        const script = new URL("./cspuz-worker.js", import.meta.url);
        let worker;
        try { worker = variant === 0 ? cspuzWorker ??= createWorker(script) : createWorker(script); }
        catch (error) {
          if (variant === 0) throw error;
          break; // the variants already started carry on
        }
        racers.set(worker, variant);
        worker.onmessage = ({ data }) => {
          if (data.id !== id) return;
          if (!data.ok) {
            fail(worker, { status: data.errorKey ? "error" : "invalid", error: data.error,
              errorKey: data.errorKey, raw: { error: data.error } }, Boolean(data.errorKey));
            return;
          }
          let result;
          try { result = cspuzResult(data); }
          catch (error) { fail(worker, { status: "error", error: String(error.message), raw: {} }); return; }
          if (count > 1) result.raw.variant = variant;
          finish(result, worker);
        };
        worker.onerror = event => {
          event.preventDefault();
          fail(worker, { status: "error", error: event.message || "Worker failed to load", errorKey: "solver_failed", raw: {} });
        };
        worker.onmessageerror = () => {
          fail(worker, { status: "error", error: "Worker message could not be read", raw: {} });
        };
        worker.postMessage({ ...message, variant });
      }
    } catch (error) {
      finish({ status: "error", error: String(error.message || error), errorKey: "solver_failed", raw: {} });
    }
  });
}

export function cspuzSolutions(board) {
  if (board.hasAnswer === false) return "0";
  if (board.isUnique === true) return "1";
  if (board.isUnique === false) return "2+";
  return "?";
}

// "failed": the kit could not read or run the puzzle. "undetermined": the uniqueness search hit its limit.
// "incomplete": unique, but the technique solver left the answer board unfinished.
export function fallbackReason(result) {
  if (result.errorKey === "error_dimensions") return null;
  if (result.status === "invalid" || result.status === "error") return "failed";
  if (result.status !== "ok") return null;
  const raw = result.raw;
  if (raw.solutions === "?") return "undetermined";
  if (raw.solutions !== "1") return null;
  if (raw.kind === "lits" && !raw.black.length) return "incomplete";
  if (raw.kind === "shakashaka" && !raw.cells.length) return "incomplete";
  // Sudoku fills the remaining cells by assumptions, so its board is already complete.
  if (raw.kind === "sudoku") return Array.isArray(raw.solution) && raw.solution.every(Boolean) ? null : "incomplete";
  // Star Battle and Nurimisaki count the full answer before rating; unsolved describes only the technique pass.
  return raw.unknown > 0 || (!["star_battle", "nurimisaki", "shakashaka", "lits", "dbchoco", "shikaku"].includes(raw.kind) && raw.unsolved > 0) || raw.status === "STOPPED" ? "incomplete" : null;
}

// Keep the cspuz example for Heyawake and the common marks for Hashiwokakero, Star Battle and Nurimisaki when the kit finds several answers.
export function multipleReason(result, kind) {
  return ["heyawake", "hashi", "star_battle", "nurimisaki", "shakashaka", "lits", "dbchoco", "shikaku"].includes(kind) && result.status === "ok" && result.raw.solutions === "2+" ? "multiple" : null;
}

export function shouldFallback(result) {
  return fallbackReason(result) !== null;
}

// Convert cspuz's doubled coordinates to the kit's row-major edge numbering.
export function dbchocoEdges(board, item) {
  const { width, height } = board;
  return board.data.filter(mark => mark.color === "green" && mark.item === item)
    .map(({ x, y }) => x % 2 === 0
      ? (y - 1) / 2 * (width - 1) + x / 2 - 1
      : (width - 1) * height + (y / 2 - 1) * width + (x - 1) / 2)
    .sort((a, b) => a - b);
}

// Restore each clue's rectangle from the complete cspuz boundary set.
function shikakuRects(raw, walls) {
  const { cols, rows, numbers } = raw;
  const blocked = new Set(walls);
  const vertical = (cols - 1) * rows;
  return numbers.map(cell => {
    const seen = new Set([cell]), queue = [cell];
    let left = cols, top = rows, right = 0, bottom = 0;
    for (const i of queue) {
      const x = i % cols, y = Math.floor(i / cols);
      left = Math.min(left, x); right = Math.max(right, x + 1);
      top = Math.min(top, y); bottom = Math.max(bottom, y + 1);
      const neighbors = [];
      if (x > 0) neighbors.push([i - 1, y * (cols - 1) + x - 1]);
      if (x + 1 < cols) neighbors.push([i + 1, y * (cols - 1) + x]);
      if (y > 0) neighbors.push([i - cols, vertical + i - cols]);
      if (y + 1 < rows) neighbors.push([i + cols, vertical + i]);
      for (const [next, edge] of neighbors) {
        if (!blocked.has(edge) && !seen.has(next)) {
          seen.add(next);
          queue.push(next);
        }
      }
    }
    return [left, top, right - left, bottom - top];
  });
}

// The kit result keeps its verdict and rating unless cspuz is needed for the verdict itself.
export function mergeFallback(result, fallback, reason) {
  if (fallback.status !== "ok") return reason === "undetermined" ? { ...fallback, engine: "cspuz-fallback" } : result;
  if (reason === "failed") return { ...fallback, engine: "cspuz-fallback" };
  if (["undetermined", "incomplete"].includes(reason) && ["dbchoco", "shikaku"].includes(result.raw.kind)) {
    const raw = { ...result.raw, solutions: fallback.solutions, rating_pending: false };
    const clearRating = () => Object.assign(raw, {
      rating_hundredths: null, top_technique: null, tier: null, step_count: null,
      unsolved: null, techniques: null, steps: null,
    });
    if (fallback.solutions === "1" && fallback.answerKind === "full") {
      const walls = dbchocoEdges(fallback.raw.board, "boldWall");
      if ((raw.unknown === 0 || raw.walls.length) && (raw.walls.length !== walls.length ||
          raw.walls.some((edge, i) => edge !== walls[i]))) clearRating();
      if (raw.kind === "shikaku") raw.rects = shikakuRects(raw, walls);
      return { ...result, raw: { ...raw, walls, status: "COMPLETED", unknown: 0 } };
    }
    clearRating();
    if (raw.kind === "shikaku") raw.rects = [];
    return { ...fallback, engine: "cspuz-fallback", raw: { ...raw, ...fallback.raw, walls: [], unknown: 1 } };
  }
  if (["undetermined", "incomplete"].includes(reason) && result.raw.kind === "shakashaka") {
    const raw = { ...result.raw, solutions: fallback.solutions, rating_pending: false };
    if (fallback.solutions === "1" && fallback.answerKind === "full") {
      const board = fallback.raw.board;
      const cells = Array(board.width * board.height).fill(0);
      const states = { aboloUpperLeft: 1, aboloUpperRight: 2, aboloLowerRight: 3, aboloLowerLeft: 4 };
      for (const mark of board.data) {
        if (Object.hasOwn(states, mark.item)) cells[(mark.y - 1) / 2 * board.width + (mark.x - 1) / 2] = states[mark.item];
      }
      if (raw.cells.length && raw.cells.some((state, i) => state !== cells[i])) {
        Object.assign(raw, { rating_hundredths: null, top_technique: null, tier: null, step_count: null, unsolved: null, techniques: null, steps: null });
      }
      return { ...result, raw: { ...raw, cells, status: "COMPLETED", unknown: 0 } };
    }
    Object.assign(raw, { rating_hundredths: null, top_technique: null, tier: null, step_count: null, unsolved: null, techniques: null, steps: null });
    return { ...fallback, engine: "cspuz-fallback", raw: { ...raw, ...fallback.raw, cells: [], unknown: 1 } };
  }
  if ((reason === "undetermined" && result.raw.kind === "nurimisaki") ||
      (["undetermined", "incomplete"].includes(reason) && result.raw.kind === "lits")) {
    const raw = { ...result.raw, solutions: fallback.solutions, rating_pending: false };
    const clearRating = () => Object.assign(raw, {
      rating_hundredths: null, top_technique: null, tier: null, step_count: null,
      unsolved: null, techniques: null, steps: null, steps_pending: false,
    });
    if (fallback.solutions === "1" && fallback.answerKind === "full") {
      const board = fallback.raw.board;
      const black = board.data.filter(cell => cell.item === (raw.kind === "lits" ? "block" : "fill"))
        .map(cell => (cell.y - 1) / 2 * board.width + (cell.x - 1) / 2)
        .sort((a, b) => a - b);
      // The cspuz uniqueness verdict also verifies the technique solver's completed board.
      if (raw.black.length && (raw.black.length !== black.length ||
          raw.black.some((cell, i) => cell !== black[i]))) {
        clearRating();
        raw.black = black;
      } else if (!raw.black.length) raw.black = black;
      return { ...result, raw: { ...raw, status: "COMPLETED", unknown: 0 } };
    }
    clearRating();
    return { ...fallback, engine: "cspuz-fallback",
      raw: { ...raw, ...fallback.raw, black: [], unknown: 1 } };
  }
  if (reason === "incomplete") {
    return fallback.solutions === "1" && fallback.answerKind === "full"
      ? { ...result, raw: { ...result.raw, fallback: fallback.raw } } : result;
  }
  return { ...fallback, engine: "cspuz-fallback",
    raw: { ...result.raw, ...fallback.raw, solutions: fallback.solutions, rating_hundredths: null } };
}

function cspuzResult(data) {
  const solve = typeof data.solve === "string" ? JSON.parse(data.solve) : data.solve;
  if (solve.status !== "ok") return { status: "invalid", error: solve.description, raw: {} };
  const solvedBoard = solve.description;
  const enumerated = typeof data.enumerate === "string" ? JSON.parse(data.enumerate) : data.enumerate;
  const example = enumerated?.status === "ok" ? enumerated.description.answers[0] : null;
  const solutions = cspuzSolutions(solvedBoard);
  const board = example ? enumerated.description.common : solvedBoard;
  return { status: "ok", engine: "cspuz", solutions,
    answerKind: solutions === "0" ? null : solutions === "1" ? "full" : example ? "example" : "common",
    raw: { engine: "cspuz", board, ...(example ? { example } : {}) } };
}

// The longer run replaces the technique summary and adds the steps; the rating stays as measured.
export function mergeSteps(result, more) {
  const raw = { ...result.raw, steps_pending: false };
  const found = more.status === "ok" ? more.raw : null;
  const same = found?.solved === true && Array.isArray(found.black) && found.black.length === raw.black.length &&
    found.black.every((cell, i) => cell === raw.black[i]);
  if (!same) return { ...result, raw: { ...raw, steps_failed: true } };
  return { ...result, raw: { ...raw, steps: found.steps, techniques: found.techniques,
    top_technique: found.top_technique, tier: found.tier, step_count: found.step_count, unsolved: 0 } };
}

// The default limits left the board open (more_pending). The kit goes on without limits; while the
// verdict is still open cspuz runs beside it, and whichever settles the board first is shown.
async function finishOpen(url, signal, kind, result, onPartial) {
  const kitStop = new AbortController();
  const cspuzStop = new AbortController();
  const stop = () => { kitStop.abort(); cspuzStop.abort(); };
  signal.addEventListener("abort", stop, { once: true });
  try {
    const finished = more => more.status === "ok" && more.raw.solutions === "1" && Array.isArray(more.raw.steps);
    const kit = solveInWorker(url, kitStop.signal, null, "more").then(more => ({ ...more, engine: "kit" }));
    // The count already found the only answer: just the rating and the steps are missing.
    if (result.raw.solutions === "1") {
      const more = await kit;
      return finished(more) ? more : result;
    }
    const cspuz = solveCspuz(url, cspuzStop.signal, kind);
    const first = await Promise.race([kit.then(more => ({ more })), cspuz.then(fallback => ({ fallback }))]);
    if (first.more) return finished(first.more) ? first.more : mergeFallback(result, await cspuz, "undetermined");
    const { fallback } = first;
    // A verdict that cannot be merged (one that came without its board) counts as cspuz failing:
    // the kit still gets its chance, and the failure is reported only if the kit stops short.
    let merged = null, failure = null;
    try { merged = mergeFallback(result, fallback, "undetermined"); } catch (error) { failure = error; }
    // pzpr wants at least one triangle in Shakashaka and cspuz does not. Where the board without any fits
    // every other rule (blank_fits) the two count differently, so there cspuz only speaks if the kit stops.
    const agreed = !failure && fallback.status === "ok" && result.raw.blank_fits !== true;
    // Several answers or none: no technique can finish the board, so the kit need not go on.
    if (agreed && ["0", "2+"].includes(fallback.solutions)) return merged;
    const unique = agreed && fallback.solutions === "1" && fallback.answerKind === "full";
    if (unique && !signal.aborted) {
      // The answer is shown now; the rating and the steps follow when the kit finishes.
      try {
        onPartial?.({ ...merged, raw: { ...merged.raw, rating_pending: true, rating_hundredths: null,
          top_technique: null, tier: null, step_count: null, unsolved: null, techniques: null, steps: null } });
      } catch {}
    }
    const more = await kit;
    // cspuz's unique answer also verifies the board the kit finished.
    if (finished(more)) return unique ? mergeFallback(more, fallback, "incomplete") : more;
    if (failure) throw failure;
    return merged;
  } finally {
    // Whichever is still at work is no longer needed. A worker that has answered stays for the next solve.
    stop();
    signal.removeEventListener("abort", stop);
  }
}

export function cancelSolve() {
  active?.abort();
}

export async function solveRaw(url, { signal, onProgress, onPartial, engine = "auto", threads = "auto", steps = false, unlimited = false } = {}) {
  active?.abort();
  const controller = new AbortController();
  active = controller;
  const abort = () => controller.abort();
  signal?.addEventListener("abort", abort, { once: true });
  if (signal?.aborted) abort();
  let result;
  try {
    if (controller.signal.aborted) result = { status: "aborted", raw: {} };
    else if (isNumlinUrl(url)) {
      const raw = await solveNumlin(url, { engine: resolveEngine(url, engine), threads: resolveThreads(threads),
        signal: controller.signal, onProgress: p => {
          // A consumer callback must not interrupt scheduler cleanup or leave a solve pending.
          if (!controller.signal.aborted) { try { onProgress?.(p); } catch {} }
        } });
      // The engines count only canonical answers; a free-cell reroute is another answer (as in cspuz-solver2).
      if (raw.status === "complete" && raw.answers === 1 && raw.answer) {
        const detour = findDetour(raw.answer);
        if (detour) Object.assign(raw, { answers: 2, canonical_answers: 1, detour });
      }
      const invalidKeys = ["error_url", "error_pairs", "error_dimensions", "error_hints", "error_engine", "error_workers"];
      result = { raw, status: raw.status === "complete" ? "ok" : raw.status === "stopped" ? "aborted"
        : invalidKeys.includes(raw.error_key) ? "invalid" : "error", error: raw.error, errorKey: raw.error_key };
    } else {
      const kind = supportedKind(url);
      if (isKitUrl(url)) {
        result = await solveInWorker(url, controller.signal, partial => {
          // Shown early only when the kit's answer stands on its own (complete, no cspuz fallback to wait for).
          partial.engine = "kit";
          if (controller.signal.aborted || fallbackReason(partial) !== null || multipleReason(partial, kind) !== null) return;
          try { onPartial?.(partial); } catch {}
        });
        result.engine = "kit";
        const open = result.status === "ok" && result.raw.more_pending === true;
        if (open) result = { ...result, raw: { ...result.raw, more_pending: false } };
        const reason = fallbackReason(result) ?? multipleReason(result, kind);
        if (open && unlimited && !controller.signal.aborted) {
          result = await finishOpen(url, controller.signal, kind, result, onPartial);
        } else if (reason && !controller.signal.aborted) {
          result = mergeFallback(result, await solveCspuz(url, controller.signal, kind), reason);
        }
        if (result.status === "ok" && result.raw.steps_pending === true) {
          if (!steps || result.raw.solutions !== "1" || controller.signal.aborted) {
            result = { ...result, raw: { ...result.raw, steps_pending: false } };
          } else {
            // The verdict and the rating are ready; only the steps need the longer run.
            try { onPartial?.(result); } catch {}
            result = mergeSteps(result, await solveInWorker(url, controller.signal, null, "steps"));
          }
        }
      } else result = { ...await solveCspuz(url, controller.signal, kind), engine: "cspuz" };
    }
    if (controller.signal.aborted) result = { ...result, status: "aborted" };
  } catch (error) {
    result = { status: controller.signal.aborted ? "aborted" : "error", error: String(error.message || error), raw: {} };
  } finally {
    signal?.removeEventListener("abort", abort);
    if (active === controller) active = null;
  }
  return result;
}
