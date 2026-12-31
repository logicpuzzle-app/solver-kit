// wasm ソルバーを実行する Web Worker。
// 重い盤面(仮置き・解数カウントの探索)でメインスレッドを塞がないための分離。
import init, { solve_url_first, solve_url_rating, solve_url_steps, solve_url_more } from "./pkg/solver_wasm.js";

const ready = init().then(() => null, error => error);

self.onmessage = async (event) => {
  const { id, url, steps, more } = event.data;
  const loadError = await ready;
  if (loadError) {
    self.postMessage({ id, ok: false, error: String(loadError?.message ?? loadError), errorKey: "solver_failed" });
    return;
  }
  try {
    // 手順だけを長い上限で求め直す依頼(既定の上限で解ききれなかった盤面)。
    if (steps) {
      self.postMessage({ id, ok: true, json: solve_url_steps(url) });
      return;
    }
    // 既定の上限で解ききれなかった盤面を、上限なしで解き直す依頼。使える手がなくなるまで返らない。
    if (more) {
      self.postMessage({ id, ok: true, json: solve_url_more(url) });
      return;
    }
    const first = solve_url_first(url);
    // へやわけは難易度の測定(人間の順の解き直し)に時間がかかる。答えと解の数を先に返してから測る。
    if (JSON.parse(first).rating_pending === true) {
      self.postMessage({ id, ok: true, partial: true, json: first });
      self.postMessage({ id, ok: true, json: solve_url_rating(url) });
    } else self.postMessage({ id, ok: true, json: first });
  } catch (err) {
    // Wasm が落ちた(panic・メモリ不足・スタックあふれ)あとのインスタンスは使い回せない。
    // errorKey を付けて、呼び出し側に Worker ごと捨てさせる。URL が読めないなどの通常の失敗には付けない。
    const trapped = err instanceof WebAssembly.RuntimeError || err instanceof RangeError || err?.name === "InternalError";
    const error = String(err?.message ?? err);
    const oversized = /(?:^|\?)shikaku\//.test(url.trim()) && error === "board too large";
    self.postMessage({ id, ok: false, error, ...(oversized ? { errorKey: "error_dimensions" } : trapped ? { errorKey: "solver_failed" } : {}) });
  }
};
