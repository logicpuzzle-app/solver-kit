import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { access, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { constants } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createServer } from "node:net";
import { fileURLToPath } from "node:url";
import { setTimeout as delay } from "node:timers/promises";

const root = fileURLToPath(new URL("../", import.meta.url));
const { boards: boardBaseline } = JSON.parse(await readFile(new URL("./fixtures/board-layout.json", import.meta.url), "utf8"));
const cspuzFixtures = JSON.parse(await readFile(new URL("./fixtures/cspuz-puzzles.json", import.meta.url), "utf8"));
const sampleFixtures = JSON.parse(await readFile(new URL("./fixtures/samples.json", import.meta.url), "utf8"));
const candidates = process.env.CHROME ? [process.env.CHROME] : [
  "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
  "/usr/bin/google-chrome", "/usr/bin/google-chrome-stable", "/usr/bin/chromium", "/usr/bin/chromium-browser",
];
const chromePath = await (async () => {
  for (const path of candidates) {
    try { await access(path, constants.X_OK); return path; } catch {}
  }
})();
if (!chromePath || typeof WebSocket !== "function") {
  console.error(`SKIP: ${!chromePath ? "headless Chrome が見つかりません。CHROME で実行ファイルを指定してください。" : "WebSocket を持つ Node 22 以降が必要です。"}`);
  process.exit(2);
}

async function availablePort(preferred) {
  const server = createServer();
  try {
    await new Promise((resolve, reject) => { server.once("error", reject); server.listen(preferred, resolve); });
  } catch (error) {
    if (error.code !== "EADDRINUSE") throw error;
    return availablePort(0);
  }
  const port = server.address().port;
  await new Promise(resolve => server.close(resolve));
  return port;
}
const solverPort = await availablePort(Number(process.env.SOLVER_PORT || 8964));
const hostPort = await availablePort(Number(process.env.SDK_HOST_PORT || 8965));
const base = `http://localhost:${solverPort}/`, host = `http://localhost:${hostPort}/`;
console.log(`SDK check: solver=${base} host=${host}`);

const children = [], pending = new Map(), exceptions = [], requests = [];
let ws, serial = 0, profile;
function launch(script, port) {
  const child = spawn(process.execPath, [script], {
    cwd: root, env: { ...process.env, PORT: String(port), SOLVER_CORS_ORIGINS: "https://sdk-extra.example" },
    stdio: ["ignore", "ignore", "pipe"],
  });
  child.log = "";
  child.stderr.on("data", b => { child.log = (child.log + b).slice(-4000); });
  child.on("error", e => { child.failure = e; });
  children.push(child);
  return child;
}
async function serve(script, port) {
  const child = launch(script, port);
  for (let i = 0; i < 100; i++) {
    if (child.failure || child.exitCode !== null) throw Error(`${script}: ${child.failure || child.log}`);
    try {
      const response = await fetch(`http://localhost:${port}/`);
      if (response.ok) {
        await delay(100);
        if (child.exitCode !== null) throw Error(child.log);
        return;
      }
    } catch {}
    await delay(100);
  }
  throw Error(`Server startup timed out: ${script}: ${child.log}`);
}
const send = (method, params = {}) => new Promise((resolve, reject) => {
  const id = ++serial;
  const timer = setTimeout(() => { pending.delete(id); reject(Error(`CDP timeout: ${method}`)); }, 180000);
  pending.set(id, { resolve, reject, timer });
  ws.send(JSON.stringify({ id, method, params }));
});
async function evaluate(expression) {
  const r = await send("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true });
  if (r.exceptionDetails) throw Error(JSON.stringify(r.exceptionDetails));
  return r.result.value;
}
async function until(expression, timeout = 180000) {
  const start = Date.now();
  while (Date.now() - start < timeout) {
    const value = await evaluate(expression);
    if (value) return value;
    await delay(100);
  }
  throw Error(`Timed out: ${expression}`);
}
async function mainBoardReady() {
  await until("!document.querySelector('#solve').disabled && (!document.querySelector('#output').hidden || !document.querySelector('#error').hidden)");
  assert.equal(await evaluate("document.querySelector('#error').hidden"), true,
    await evaluate("document.querySelector('#error').textContent"));
}
// One of the Shakashaka kit's own boards, ten by ten times, each copy walled off from the next. The count
// finds the only answer, the default limits for a board over 900 cells stop short of the steps, and a run
// without limits finishes it.
function tiledShakashaka() {
  const small = [];
  for (const ch of ".1b11chccjcch22c..djdhchchbh2d3bncd.cb111.g..") {
    const value = parseInt(ch, 16);
    if (ch === ".") small.push(".");
    else if (value < 15) small.push(String(value % 5), ..."g".repeat(Math.floor(value / 5)));
    else small.push(..."g".repeat(ch.charCodeAt(0) - 102));
  }
  while (small.length < 100) small.push("g");
  let body = "";
  for (let y = 0; y < 109; y++) for (let x = 0; x < 109; x++) body += x % 11 < 10 && y % 11 < 10 ? small[y % 11 * 10 + x % 11] : ".";
  return `p?shakashaka/109/109/${body}`;
}

// Tile the kit's own 5x5 example. Its copies have a unique solution and use only basic moves.
function tiledShikaku(size) {
  const small = [];
  for (const ch of sampleFixtures.shikaku.easy.split("/").at(-1)) {
    if (ch >= "g" && ch <= "z") small.push(...Array(ch.charCodeAt(0) - 102).fill("g"));
    else small.push(ch);
  }
  while (small.length < 25) small.push("g");
  let body = "";
  for (let y = 0; y < size; y++) for (let x = 0; x < size; x++) body += small[(y % 5) * 5 + x % 5];
  return `p?shikaku/${size}/${size}/${body}`;
}

function contract(r, kind) {
  assert.equal(r.kind, kind);
  assert.equal(r.status, "ok", JSON.stringify(r));
  assert.ok(["0", "1", "2+", "?"].includes(r.solutions));
  assert.ok(Number.isFinite(r.elapsedMs) && r.elapsedMs >= 0);
  assert.ok(r.raw && typeof r.raw === "object");
  assert.ok(["kit", "numlin", "cspuz", "cspuz-fallback"].includes(r.engine));
  assert.ok(["full", "example", "common", null].includes(r.answerKind));
  assert.ok(r.displayName === null || (typeof r.displayName.ja === "string" && typeof r.displayName.en === "string"));
  const cspuz = r.engine.startsWith("cspuz");
  if (cspuz || kind === "numlin" || r.solutions !== "1" || r.raw.rating_hundredths === null) {
    assert.equal(r.rating, null); assert.equal(r.stars, null);
  } else {
    assert.equal(r.rating, (r.raw.rating_hundredths + 50) / 100);
    assert.ok(r.rating >= 1 && r.rating <= 5.99);
    assert.ok(Number.isFinite(r.rating));
    assert.equal(r.stars, Math.min(5, Math.floor(r.rating)));
  }
  if (cspuz || kind === "numlin") assert.equal(r.difficultyVersion, null);
  else assert.equal(r.difficultyVersion, r.raw.difficulty_version);
}

try {
  await serve("server.js", solverPort);
  await serve("scripts/sdk-host.mjs", hostPort);
  for (const origin of ["https://puzsq.logicpuzzle.app", "https://puzsq-v3.logicpuzzle.app",
    "https://puzsq-dev-lhbvc.logicpuzzle.app", "https://puzsq-v3-dev-q32zfgk.logicpuzzle.app",
    "http://localhost:8965", "http://127.0.0.1:12345", "https://sdk-extra.example"]) {
    for (const method of ["GET", "HEAD", "OPTIONS"]) {
      const response = await fetch(base + "sdk/v1/index.js", { method, headers: { Origin: origin } });
      assert.equal(response.headers.get("access-control-allow-origin"), origin);
      assert.match(response.headers.get("vary"), /\bOrigin\b/);
      if (method === "OPTIONS") assert.equal(response.status, 204);
      else assert.equal(response.headers.get("cache-control"), "no-cache");
    }
  }
  for (const origin of ["https://example.com", "https://puzsq.logicpuzzle.app.evil.test", "http://localhost.evil.test:8965", "null"]) {
    for (const method of ["GET", "OPTIONS"]) {
      const response = await fetch(base + "sdk/v1/index.js", { method, headers: { Origin: origin } });
      assert.equal(response.headers.get("access-control-allow-origin"), null);
    }
  }
  for (const path of ["pkg/solver_wasm_bg.wasm", "numlin/dfs_solver.wasm", "numlin/cspuz_solver_backend.wasm"]) {
    const r = await fetch(base + path, { headers: { Origin: new URL(host).origin } });
    assert.equal(r.status, 200); assert.match(r.headers.get("content-type"), /^application\/wasm\b/);
    assert.equal(r.headers.get("cache-control"), "no-cache");
    assert.equal(r.headers.get("access-control-allow-origin"), new URL(host).origin);
  }
  console.log("PASS HTTP CORS allowlist, extra origins, GET/HEAD/OPTIONS, wasm MIME and cache");

  profile = await mkdtemp(join(tmpdir(), "solver-sdk-chrome-"));
  const chrome = spawn(chromePath, ["--headless=new", "--disable-gpu", "--remote-debugging-port=0",
    `--user-data-dir=${profile}`, "--no-first-run", "--no-default-browser-check", "--disable-background-networking",
    "--disable-background-timer-throttling", "--disable-renderer-backgrounding", "about:blank"],
  { stdio: ["ignore", "ignore", "pipe"] });
  children.push(chrome);
  let stderr = "", launchError, port;
  chrome.stderr.on("data", b => { stderr = (stderr + b).slice(-4000); });
  chrome.on("error", e => { launchError = e; });
  for (let i = 0; i < 150; i++) {
    if (launchError || chrome.exitCode !== null || chrome.signalCode) break;
    try { port = Number((await readFile(join(profile, "DevToolsActivePort"), "utf8")).split("\n")[0]); break; } catch {}
    await delay(100);
  }
  if (!port) {
    console.error(`SKIP: headless Chrome を起動できません: ${launchError || stderr}`);
    process.exitCode = 2;
  } else {
    const debug = `http://127.0.0.1:${port}`;
    const version = await (await fetch(debug + "/json/version")).json();
    const target = await (await fetch(debug + "/json/new?about:blank", { method: "PUT" })).json();
    ws = new WebSocket(target.webSocketDebuggerUrl);
    await new Promise((resolve, reject) => { ws.addEventListener("open", resolve, { once: true }); ws.addEventListener("error", reject, { once: true }); });
    ws.addEventListener("message", ({ data }) => {
      const m = JSON.parse(data);
      if (m.id) {
        const p = pending.get(m.id); if (!p) return;
        pending.delete(m.id); clearTimeout(p.timer);
        if (m.error) p.reject(Error(JSON.stringify(m.error))); else p.resolve(m.result);
      } else if (m.method === "Runtime.exceptionThrown") exceptions.push(m.params);
      else if (m.method === "Network.requestWillBeSent") requests.push(m.params.request.url);
    });
    await send("Runtime.enable"); await send("Page.enable"); await send("Network.enable");
    await send("Page.addScriptToEvaluateOnNewDocument", { source: `
      window.testWorkers=[];window.blobs=new Set();window.revoked=[];
      const NativeWorker=window.Worker, create=URL.createObjectURL.bind(URL), revoke=URL.revokeObjectURL.bind(URL);
      URL.createObjectURL=b=>{const u=create(b);window.blobs.add(u);return u};
      URL.revokeObjectURL=u=>{window.blobs.delete(u);window.revoked.push(u);revoke(u)};
      window.Worker=class extends NativeWorker {
        constructor(url,options){
          super(url,options);this.testUrl=String(url);this.testTerminated=false;window.testWorkers.push(this);
          // A test can keep back the final two-stage kit result (window.holdFinal) to look at the page while the rating is pending.
          this.addEventListener('message',e=>{
            const d=e.data;
            if(!window.holdFinal||!d||!d.ok||d.partial||typeof d.json!=='string'||!['heyawake','hashi','star_battle','nurimisaki'].includes(JSON.parse(d.json).kind))return;
            e.stopImmediatePropagation();
            window.releaseFinal=()=>{window.holdFinal=false;this.dispatchEvent(new MessageEvent('message',{data:d}))};
          });
        }
        terminate(){this.testTerminated=true;return super.terminate()}
      };
      window.boardSnapshot=svg=>({
        viewBox:svg.getAttribute('viewBox'),width:svg.getAttribute('width'),elements:svg.querySelectorAll('*').length,
        tags:[...svg.children].reduce((counts,n)=>(counts[n.localName]=(counts[n.localName]||0)+1,counts),{}),
      });
      window.boardAppearance=svg=>[svg,...svg.querySelectorAll('*')].map(n=>{
        const s=getComputedStyle(n);
        return [n.localName,n.textContent,s.fill,s.stroke,s.strokeWidth,s.strokeLinecap,s.strokeLinejoin,
          s.fontFamily,s.fontSize,s.fontWeight,s.textAnchor,s.dominantBaseline];
      });
    ` });
    await send("Page.navigate", { url: host + "?sdk=" + encodeURIComponent(base + "sdk/v1/index.js") });
    await until("window.sdk");
    assert.equal(await evaluate("sdk.VERSION"), "1.43.0");
    assert.deepEqual(await evaluate("Object.keys(sdk).sort()"), ["VERSION", "renderAnswer", "solve", "supportedKind"]);
    await evaluate("window.renderResults={};document.body.style.cssText='background:#171717;color:#fff;font-family:serif;font-weight:900'");
    const urls = [...Object.values(sampleFixtures.kit), ...sampleFixtures.numlin];
    const samples = {};
    for (const url of urls) {
      const kind = await evaluate(`sdk.supportedKind(${JSON.stringify(url)})`);
      if (kind && !samples[kind]) samples[kind] = url;
    }
    assert.equal(Object.keys(samples).length, 11);
    const sdkBoards = {}, sdkAppearance = {};
    for (const [kind, url] of Object.entries(samples)) {
      const result = await evaluate(`(async()=>{
        const r=await sdk.solve(${JSON.stringify(url)});renderResults[${JSON.stringify(kind)}]=r;return r;
      })()`);
      contract(result, kind); assert.equal(result.solutions, "1");
      if (kind !== "numlin") assert.ok(Number.isFinite(result.rating), kind);
      const rendered = await evaluate(`(()=>{
        const r=renderResults[${JSON.stringify(kind)}];
        const svg=sdk.renderAnswer(r,{labels:{answer:'解答',problem:'問題'}});
        document.querySelector('#board').replaceChildren(svg);
        const background=svg?.firstElementChild;
        const otherDoc=document.implementation.createHTMLDocument('');
        const foreign=sdk.renderAnswer(r,{doc:otherDoc});
        return {isSVG:svg instanceof SVGSVGElement,label:svg.getAttribute('aria-label'),
          background:background?.localName==='rect'&&background.getAttribute('fill')==='#fff'&&
            Number(background.getAttribute('width'))>0&&Number(background.getAttribute('height'))>0,
          snapshot:boardSnapshot(svg),appearance:boardAppearance(svg),
          defaultLabel:sdk.renderAnswer(r).getAttribute('aria-label'),
          document:foreign.ownerDocument===otherDoc&&[...foreign.querySelectorAll('*')].every(n=>n.ownerDocument===otherDoc),
          paths:[...svg.querySelectorAll('polyline')].map(n=>({stroke:n.getAttribute('stroke'),fill:n.getAttribute('fill'),
            width:n.getAttribute('stroke-width'),cap:n.getAttribute('stroke-linecap'),join:n.getAttribute('stroke-linejoin')}))};
      })()`);
      assert.equal(rendered.isSVG, true, kind); assert.equal(rendered.background, true, kind);
      assert.equal(rendered.label, "解答"); assert.equal(rendered.defaultLabel, "Answer");
      assert.equal(rendered.document, true, kind);
      assert.match(rendered.snapshot.viewBox, /^-?\d+ -?\d+ \d+ \d+$/);
      assert.ok(rendered.snapshot.elements > 0); assert.ok(Number(rendered.snapshot.width) > 0);
      sdkBoards[kind] = rendered.snapshot; sdkAppearance[kind] = rendered.appearance;
      if (kind === "numlin") {
        assert.ok(rendered.paths.length > 0);
        for (const path of rendered.paths) {
          assert.match(path.stroke, /^#[0-9a-f]{6}$/i);
          assert.deepEqual({ ...path, stroke: null }, { stroke: null, fill: "none", width: "4", cap: "round", join: "round" });
        }
      }
      console.log(JSON.stringify({ test: "cross-origin example", kind, status: result.status, solutions: result.solutions,
        rating: result.rating, elapsedMs: Math.round(result.elapsedMs) }));
    }
    const sat = await evaluate("sdk.solve('p?numlin/2/2/1h1',{engine:'sat',threads:2,onProgress:()=>{throw Error('consumer callback')}})");
    contract(sat, "numlin"); assert.equal(sat.raw.engine, "sat");
    assert.equal(await evaluate(`sdk.renderAnswer(${JSON.stringify(sat)}).querySelectorAll('polyline').length>0`), true);
    // Canonically unique but a path can be rerouted through free cells: not unique (cspuz-solver2 agrees).
    for (const engine of ["dfs", "sat"]) {
      const detour = await evaluate(`sdk.solve('https://puzz.link/p?numlin/5/5/l1q1l',{engine:'${engine}',threads:2}).then(r=>({r,
        dashed:sdk.renderAnswer(r).querySelectorAll('polyline.answer-detour').length}))`);
      contract(detour.r, "numlin");
      assert.equal(detour.r.solutions, "2+", engine); assert.equal(detour.r.answerKind, "example", engine);
      assert.equal(detour.r.raw.canonical_answers, 1, engine); assert.ok(detour.r.raw.detour.length >= 2, engine);
      assert.equal(detour.dashed, 1, engine);
    }
    assert.equal(await evaluate("document.querySelectorAll('link[rel=stylesheet]').length"), 0);
    assert.ok(!requests.some(url => new URL(url).pathname.endsWith("/style.css")), "Host loaded solver CSS");
    assert.equal(await evaluate(`(()=>{
      for(const r of Object.values(renderResults)) {
        const raw=structuredClone(r.raw);raw.solutions='0';raw.answer=null;
        if(raw.kind==='sudoku')raw.solution=raw.problem.slice();
        const svg=sdk.renderAnswer({...r,raw},{labels:{problem:'問題'}});
        if(!(svg instanceof SVGSVGElement)||svg.getAttribute('aria-label')!=='問題')return false;
        if(svg.querySelector('polyline,[stroke="#2456d6"],[stroke="#008000"]'))return false;
        if(sdk.renderAnswer({...r,raw}).getAttribute('aria-label')!=='Problem')return false;
      }
      return [undefined,null,{}, {status:'ok'}, {status:'ok',raw:{}},
        {status:'ok',raw:{kind:'unknown'}}, {status:'ok',raw:{kind:'numlin',width:0,height:0,clues:[]}}]
        .every(r=>sdk.renderAnswer(r)===null)&&['unsupported','invalid','aborted','error']
        .every(status=>sdk.renderAnswer({status,raw:renderResults.sudoku.raw})===null);
    })()`), true);
    console.log("PASS renderAnswer: 11 SVG boards, white backgrounds, labels, custom Document, CSS-free SAT/DFS paths and problem fallback");
    assert.ok(!requests.some(url => url.includes("i18n.js")), "SDK imported i18n.js");
    assert.ok(await evaluate("testWorkers.length>0 && testWorkers.every(w=>w.testUrl.startsWith('blob:'))"));
    assert.equal(await evaluate("blobs.size"), 0);
    console.log("PASS cross-origin SAT/DFS workers, callback isolation, no i18n import, blob URLs released after loading");

    for (const [url, status] of [["https://puzz.link/p?__unsupported__/2/2/0", "unsupported"],
      ["broken URL", "invalid"], ["https://puzz.link/p?sudoku/broken", "invalid"], ["p?numlin/2/2/1", "invalid"]]) {
      const result = await evaluate(`sdk.solve(${JSON.stringify(url)})`);
      assert.equal(result.status, status); assert.equal(result.rating, null); assert.equal(result.solutions, null);
      assert.equal(await evaluate(`sdk.renderAnswer(${JSON.stringify(result)})`), null);
    }
    assert.equal(await evaluate("sdk.supportedKind('https://puzz.link/p?__unsupported__/2/2/0')"), null);
    // heyawacky (irregular Heyawake) is pzpr's alias of heyawake and is solved by the same kit.
    assert.equal(await evaluate("sdk.supportedKind('https://puzz.link/p?heyawacky/6/6/aa66aapv0fu0g2i3k')"), "heyawake");
    const wacky = await evaluate("sdk.solve('https://puzz.link/p?heyawacky/6/6/aa66aapv0fu0g2i3k')");
    const plain = await evaluate("sdk.solve('https://puzz.link/p?heyawake/6/6/aa66aapv0fu0g2i3k')");
    assert.equal(wacky.kind, "heyawake"); assert.equal(wacky.status, plain.status); assert.equal(wacky.rating, plain.rating);
    // Nurikabe counts lattice points: a board with no slack is solved by techniques alone.
    const nk = await evaluate(`sdk.solve(${JSON.stringify(sampleFixtures.nurikabe.tight)})`);
    contract(nk, "nurikabe");
    assert.equal(nk.engine, "kit"); assert.equal(nk.solutions, "1"); assert.equal(nk.difficultyVersion, 6);
    assert.equal(nk.raw.status, "COMPLETED"); assert.equal(nk.raw.level, 4);
    assert.equal(nk.raw.lattice_slack, 0); assert.ok(nk.raw.lattice_cells > 0);
    const nkHidden = await evaluate(`sdk.solve(${JSON.stringify(sampleFixtures.nurikabe.hidden)})`);
    assert.equal(nkHidden.kind, "nurikabe"); assert.equal(nkHidden.raw.lattice_slack, null); assert.equal(nkHidden.raw.lattice_cells, 0);
    assert.equal(nkHidden.raw.wall_count_slack, null); assert.equal(nkHidden.raw.wall_count_cells, 0);
    // Nurikabe also counts the walls: with few walls, islands must pack into tight boxes or hug the rim.
    const nkWalls = await evaluate(`sdk.solve(${JSON.stringify(sampleFixtures.nurikabe.walls)})`);
    contract(nkWalls, "nurikabe");
    assert.equal(nkWalls.solutions, "1"); assert.equal(nkWalls.raw.status, "COMPLETED"); assert.equal(nkWalls.raw.level, 4);
    assert.equal(nkWalls.raw.wall_count_slack, 4); assert.ok(nkWalls.raw.wall_count_cells > 0);
    // The count also arranges the islands around the rim: with clues one cell in from the rim, no trial is needed.
    const nkRim = await evaluate(`sdk.solve(${JSON.stringify(sampleFixtures.nurikabe.rim)})`);
    contract(nkRim, "nurikabe");
    assert.equal(nkRim.solutions, "1"); assert.equal(nkRim.raw.status, "COMPLETED"); assert.equal(nkRim.raw.level, 4);
    assert.equal(nkRim.raw.wall_count_slack, 6); assert.ok(nkRim.raw.wall_count_cells > 0);
    // Splitting the slack only runs when nested trials stall, so these boards never reach it.
    assert.equal(nk.raw.split_branches, 0); assert.equal(nkRim.raw.split_branches, 0);
    // Hashiwokakero uses the kit for a unique solution, with the same result for all URL aliases.
    const sb = await evaluate("renderResults.star_battle");
    const sb2 = await evaluate(`sdk.solve(${JSON.stringify(sampleFixtures.starbattle.k2)})`);
    for (const result of [sb, sb2]) {
      contract(result, "star_battle");
      assert.equal(result.engine, "kit"); assert.equal(result.solutions, "1");
      assert.equal(result.answerKind, "full"); assert.equal(result.difficultyVersion, 1);
      assert.ok(result.rating >= 1 && result.rating <= 5.99);
      assert.ok(result.stars >= 1 && result.stars <= 5);
      const raw = result.raw;
      assert.equal(raw.stars.length, raw.star_count * raw.rows);
      assert.equal(raw.steps.length, raw.step_count);
      assert.deepEqual(raw.steps.flatMap(s => s.stars).sort((a,b)=>a-b), raw.stars);
      assert.ok(raw.steps.every(s => s.crosses.every(cell => !raw.stars.includes(cell))));
      assert.equal(raw.top_technique.rank, Math.max(...raw.steps.map(s => s.rank)));
      const drawings = await evaluate(`(()=>{
        const r=${JSON.stringify(result)}, steps=r.raw.steps;
        const show=o=>sdk.renderAnswer(r,o);
        const answer=show(), start=show({step:0}), middle=show({step:Math.ceil(steps.length/2)}), end=show({step:steps.length});
        return {svg:answer instanceof SVGSVGElement, answer:answer.querySelectorAll('polygon').length,
          start:start.querySelectorAll('polygon,path').length, end:end.querySelectorAll('polygon').length,
          crosses:end.querySelectorAll('path').length,
          current:!!middle.querySelector('polygon[fill*="--hw-step-current-stroke"],path[stroke*="--hw-step-current-stroke"]')};
      })()`);
      assert.deepEqual(drawings, {svg:true, answer:raw.stars.length, start:0, end:raw.stars.length,
        crosses:raw.rows*raw.cols-raw.stars.length, current:true});
    }
    const stagedSB = await evaluate(`(async()=>{
      const parts=[];const final=await sdk.solve(${JSON.stringify(samples.star_battle)},{onPartial:r=>parts.push(r)});
      return {parts,final};
    })()`);
    assert.equal(stagedSB.parts.length,1);
    const sbPart = stagedSB.parts[0];
    contract(sbPart,"star_battle");
    assert.equal(sbPart.ratingPending,true); assert.equal(sbPart.rating,null);
    assert.equal(sbPart.solutions,"1"); assert.equal(sbPart.answerKind,"full");
    assert.deepEqual(sbPart.raw.stars,sb.raw.stars); assert.equal(sbPart.raw.steps,null);
    assert.equal(stagedSB.final.ratingPending,false); assert.deepEqual(stagedSB.final.raw,sb.raw);
    // Yajilin: the answer comes first from the default solver, the rating from the human cascade.
    const yj = await evaluate("renderResults.yajilin");
    contract(yj, "yajilin");
    assert.equal(yj.engine, "kit"); assert.equal(yj.answerKind, "full"); assert.equal(yj.difficultyVersion, 6);
    assert.ok(yj.raw.level >= 1 && yj.raw.level <= 9); assert.ok(yj.raw.dp >= 10);
    assert.equal(yj.raw.rating_pending, false); assert.equal(yj.raw.rating_skipped, false);
    // The steps, added up, are the answer: every shaded cell and every line segment exactly once.
    const yjSum = key => yj.raw.steps.flatMap(step => step[key]).map(String).sort();
    for (const key of ["blacks", "hlines", "vlines"]) assert.deepEqual(yjSum(key), yj.raw[key].map(String).sort(), key);
    assert.ok(yj.raw.steps.every(step => step.kind >= 1 && step.kind <= 28 && step.level >= 1 && step.level <= yj.raw.level &&
      step.basic === (step.kind === 1) && step.reasons.every(reason => typeof reason === "string")));
    const stagedYJ = await evaluate(`(async()=>{
      const parts=[];const final=await sdk.solve(${JSON.stringify(samples.yajilin)},{onPartial:r=>parts.push(r)});
      return {parts,final};
    })()`);
    assert.equal(stagedYJ.parts.length,1);
    const yjPart = stagedYJ.parts[0];
    contract(yjPart,"yajilin");
    assert.equal(yjPart.ratingPending,true); assert.equal(yjPart.rating,null);
    assert.equal(yjPart.solutions,"1"); assert.equal(yjPart.answerKind,"full");
    assert.deepEqual(yjPart.raw.blacks,yj.raw.blacks); assert.deepEqual(yjPart.raw.hlines,yj.raw.hlines);
    assert.equal(yjPart.raw.steps,null);
    assert.equal(stagedYJ.final.ratingPending,false); assert.deepEqual(stagedYJ.final.raw,yj.raw);
    const multiSB = await evaluate(`sdk.solve(${JSON.stringify(sampleFixtures.starbattle.multiple)})`);
    contract(multiSB,"star_battle");
    assert.equal(multiSB.solutions,"2+"); assert.equal(multiSB.rating,null);
    assert.equal(multiSB.engine,"cspuz-fallback"); assert.equal(multiSB.answerKind,"common");
    assert.ok(multiSB.raw.board); assert.deepEqual(multiSB.raw.stars,[]);
    assert.ok(await evaluate(`sdk.renderAnswer(${JSON.stringify(multiSB)}) instanceof SVGSVGElement`));
    const noSB = await evaluate(`sdk.solve(${JSON.stringify(sampleFixtures.starbattle.none)})`);
    contract(noSB,"star_battle"); assert.equal(noSB.solutions,"0"); assert.equal(noSB.rating,null);
    assert.equal(noSB.engine,"kit");
    assert.equal(await evaluate(`(async()=>{
      const {cspuzQuery}=await import(${JSON.stringify(base+"sdk/kinds.js")});
      return cspuzQuery(${JSON.stringify(samples.star_battle)},"star_battle");
    })()`), samples.star_battle.split("?")[1]);
    // A trial step on a self-made one-cell board shows the opposite mark and the assumption outline.
    assert.ok(await evaluate(`(()=>{
      const raw={kind:'star_battle',cols:1,rows:1,rooms:[0],stars:[0],solutions:'1',
        steps:[{technique:'trial',rank:13,basic:false,stars:[0],crosses:[],focus:[0],assumed:{cell:0,star:false}}]};
      const svg=sdk.renderAnswer({status:'ok',raw},{step:1});
      return !!svg.querySelector('polygon[fill*="--hw-step-current-stroke"]')&&
        !!svg.querySelector('rect.hw-step-assumption[stroke-dasharray]')&&
        !svg.querySelector('.hw-step-seed');
    })()`));
    console.log("PASS SDK Star Battle: K=1 and K=2, unique and nonunique, two stages, CSS-free steps and cspuz common board");


    for (const url of [sampleFixtures.shakashaka.easy, sampleFixtures.shakashaka.hard]) {
      const run = await evaluate(`(async()=>{const parts=[];const result=await sdk.solve(${JSON.stringify(url)},{onPartial:r=>parts.push(r)});return {result,parts}})()`);
      const result = run.result;
      contract(result, "shakashaka");
      assert.equal(result.solutions, "1");
      assert.equal(result.answerKind, "full");
      assert.equal(result.raw.unsolved, 0);
      assert.equal(result.raw.difficulty_version, 2);
      assert.equal(run.parts.length, 1);
      assert.equal(run.parts[0].raw.rating_pending, true);
      const cells = Array(result.raw.cells.length).fill(0);
      for (const step of result.raw.steps) {
        for (const [cell, state] of step.triangles) cells[cell] = state;
        for (const cell of step.white) assert.equal(result.raw.cells[cell], 0);
      }
      assert.deepEqual(cells, result.raw.cells);
      assert.equal(await evaluate(`sdk.renderAnswer(${JSON.stringify(result)},{step:0}).querySelectorAll('polygon').length`), 0);
      assert.equal(await evaluate(`sdk.renderAnswer(${JSON.stringify(result)},{step:${result.raw.steps.length}}).querySelectorAll('.hw-step-triangle').length`), cells.filter(Boolean).length);
    }
    for (const [key, solutions] of [["multiple", "2+"], ["none", "0"]]) {
      const result = await evaluate(`sdk.solve(${JSON.stringify(sampleFixtures.shakashaka[key])})`);
      contract(result, "shakashaka");
      assert.equal(result.solutions, solutions);
      assert.equal(result.rating, null);
    }
    console.log("PASS Shakashaka count, rating, steps, partial and nonunique");
    for (const key of ["easy", "hard"]) {
      const url = sampleFixtures.lits[key];
      const run = await evaluate(`(async()=>{const parts=[];const result=await sdk.solve(${JSON.stringify(url)},{onPartial:r=>parts.push(r)});return {result,parts}})()`);
      const result = run.result;
      contract(result, "lits");
      assert.equal(result.solutions, "1");
      assert.equal(result.answerKind, "full");
      assert.equal(result.raw.unsolved, 0);
      assert.equal(result.raw.difficulty_version, 1);
      assert.equal(result.raw.rooms.length, result.raw.cols * result.raw.rows);
      assert.ok(result.raw.techniques.every((t,i,all)=>!i || all[i-1].tier <= t.tier));
      assert.equal(result.raw.steps.length, result.raw.step_count);
      assert.equal(run.parts.length, 1);
      assert.equal(run.parts[0].raw.rating_pending, true);
      assert.deepEqual(result.raw.steps.flatMap(s=>s.black).sort((a,b)=>a-b), result.raw.black);
      assert.ok(result.raw.steps.every(s=>s.white.every(i=>!result.raw.black.includes(i))));
      if (key === "hard") assert.ok(result.raw.steps.some(s=>s.assumed.length));
      assert.equal(await evaluate(`sdk.renderAnswer(${JSON.stringify(result)},{step:0}).querySelectorAll('.hw-step-black').length`), 0);
      assert.equal(await evaluate(`sdk.renderAnswer(${JSON.stringify(result)},{step:${result.raw.steps.length}}).querySelectorAll('.hw-step-black').length`), result.raw.black.length);
    }
    for (const [key, solutions] of [["multiple", "2+"], ["none", "0"]]) {
      const result = await evaluate(`sdk.solve(${JSON.stringify(sampleFixtures.lits[key])})`);
      contract(result, "lits");
      assert.equal(result.solutions, solutions);
      assert.equal(result.rating, null);
      if (key === "multiple") {
        assert.equal(result.engine, "cspuz-fallback");
        assert.equal(result.answerKind, "common");
      }
    }
    console.log("PASS LITS count, rating, steps, partial and nonunique");
    for (const key of ["easy", "hard"]) {
      const url = sampleFixtures.dbchoco[key];
      const run = await evaluate(`(async()=>{const parts=[];const result=await sdk.solve(${JSON.stringify(url)},{onPartial:r=>parts.push(r)});return {result,parts}})()`);
      const { result, parts } = run;
      contract(result, "dbchoco");
      assert.equal(result.engine, "kit");
      assert.equal(result.solutions, "1");
      assert.equal(result.answerKind, "full");
      assert.equal(result.raw.unsolved, 0);
      assert.equal(result.difficultyVersion, 1);
      assert.equal(result.raw.gray.length, result.raw.cols * result.raw.rows);
      assert.equal(result.raw.clues.length, result.raw.gray.length);
      assert.equal(result.raw.steps.length, result.raw.step_count);
      assert.equal(parts.length, 1);
      assert.equal(parts[0].ratingPending, true);
      assert.equal(parts[0].raw.steps, null);
      assert.deepEqual(parts[0].raw.walls, result.raw.walls);
      assert.deepEqual(result.raw.steps.flatMap(s=>s.wall).sort((a,b)=>a-b), result.raw.walls);
      assert.ok(result.raw.steps.every(s=>s.open.every(i=>!result.raw.walls.includes(i))));
      if (key === "hard") {
        assert.ok(result.raw.steps.some(s=>s.assumed.length));
        assert.ok(result.raw.steps.some(s=>s.shapes.length));
      }
      assert.equal(await evaluate(`sdk.renderAnswer(${JSON.stringify(result)},{step:0}).querySelectorAll('.hw-step-wall,.hw-step-open').length`), 0);
      assert.equal(await evaluate(`sdk.renderAnswer(${JSON.stringify(result)},{step:${result.raw.steps.length}}).querySelectorAll('.hw-step-wall').length`), result.raw.walls.length);
      assert.equal(await evaluate(`sdk.renderAnswer(${JSON.stringify(result)},{step:${result.raw.steps.length}}).querySelectorAll('.hw-step-open').length`), result.raw.steps.flatMap(s=>s.open).length);
    }
    for (const [key, solutions] of [["multiple", "2+"], ["none", "0"]]) {
      const result = await evaluate(`sdk.solve(${JSON.stringify(sampleFixtures.dbchoco[key])})`);
      contract(result, "dbchoco");
      assert.equal(result.solutions, solutions);
      assert.equal(result.rating, null);
      if (key === "multiple") {
        assert.equal(result.engine, "cspuz-fallback");
        assert.equal(result.answerKind, "common");
      }
    }
    const noWalls = await evaluate(`sdk.solve('p?dbchoco/2/1/8h')`);
    contract(noWalls, "dbchoco");
    assert.equal(noWalls.solutions, "1");
    assert.equal(noWalls.answerKind, "full");
    assert.deepEqual(noWalls.raw.walls, []);
    assert.equal(noWalls.engine, "kit");
    // Compare every self-authored answer with cspuz, using both green wall and cross marks.
    const dbchocoUrls = (await Promise.all(["own.tsv", "own-extra.tsv"].map(async file =>
      (await readFile(new URL(`../../kits/dbchoco-kit/testdata/${file}`, import.meta.url), "utf8"))
        .trim().split(/\r?\n/).map(line => line.split("\t").at(-1))))).flat();
    assert.equal(dbchocoUrls.length, 200);
    await evaluate(`(async()=>{
      window.dbWasm=await import(${JSON.stringify(base+"pkg/solver_wasm.js")}); await dbWasm.default();
      window.dbCspuz=await (await import(${JSON.stringify(base+"numlin/cspuz_solver_backend.js")})).default();
      window.dbCall=(await import(${JSON.stringify(base+"sdk/cspuz-api.js")})).callCspuz;
      window.dbEdges=(await import(${JSON.stringify(base+"sdk/solver.js")})).dbchocoEdges;
    })()`);
    const firstTimes = [], ratingTimes = [];
    for (const url of dbchocoUrls) {
      const compared = await evaluate(`(()=>{
        const url=${JSON.stringify(url)};
        const start=performance.now(), first=JSON.parse(dbWasm.solve_url_first(url)), firstMs=performance.now()-start;
        const ratingStart=performance.now(), raw=JSON.parse(dbWasm.solve_url_rating(url)), ratingMs=performance.now()-ratingStart;
        const cspuz=dbCall(dbCspuz,'_solve_problem','https://puzz.link/p?'+url).description;
        const walls=dbEdges(cspuz,'boldWall');
        const total=(raw.cols-1)*raw.rows+(raw.rows-1)*raw.cols;
        const crosses=dbEdges(cspuz,'cross');
        return {firstMs,ratingMs,solutions:first.solutions,unique:cspuz.isUnique,rawWalls:raw.walls,walls,total,crosses,unsolved:raw.unsolved};
      })()`);
      assert.equal(compared.unique, true, url);
      assert.equal(compared.unsolved, 0, url);
      assert.deepEqual(compared.rawWalls, compared.walls, url);
      assert.deepEqual([...compared.walls, ...compared.crosses].sort((a,b)=>a-b),
        Array.from({length: compared.total}, (_, i) => i), url);
      firstTimes.push(compared.firstMs);
      ratingTimes.push(compared.ratingMs);
      if (firstTimes.length % 25 === 0) console.log(`Double Choco: ${firstTimes.length}/200 answers compared`);
    }
    const timing = values => {
      const sorted = values.slice().sort((a,b)=>a-b), n = sorted.length;
      return `median ${((sorted[(n-1)>>1]+sorted[n>>1])/2).toFixed(2)} ms, max ${sorted.at(-1).toFixed(2)} ms`;
    };
    console.log(`PASS Double Choco: 200 cspuz answers match; first ${timing(firstTimes)}; rating ${timing(ratingTimes)}`);
    console.log("PASS Double Choco count, rating, steps, partial and nonunique");
    for (const key of ["easy", "hard", "unknown"]) {
      const url = sampleFixtures.shikaku[key];
      const { result, parts } = await evaluate(`(async()=>{const parts=[];const result=await sdk.solve(${JSON.stringify(url)},{onPartial:r=>parts.push(r)});return {result,parts}})()`);
      contract(result, "shikaku");
      assert.equal(result.engine, "kit");
      assert.equal(result.solutions, "1");
      assert.equal(result.answerKind, "full");
      assert.equal(result.raw.unsolved, 0);
      assert.equal(result.difficultyVersion, 1);
      assert.equal(parts.length, 1);
      assert.equal(parts[0].ratingPending, true);
      assert.equal(parts[0].raw.steps, null);
      assert.deepEqual(parts[0].raw.walls, result.raw.walls);
      assert.deepEqual(parts[0].raw.rects, result.raw.rects);
      const raw = result.raw;
      assert.equal(raw.steps.length, raw.step_count);
      if (key === "hard") assert.ok(raw.steps.some(s=>s.tier>=4 && s.assumed.length));
      if (key === "unknown") assert.ok(raw.clues.includes(-2));
      assert.equal(await evaluate(`sdk.renderAnswer(${JSON.stringify(result)},{step:0}).querySelectorAll('circle').length`), raw.numbers.length);
      assert.equal(await evaluate(`sdk.renderAnswer(${JSON.stringify(result)},{step:${raw.steps.length}}).querySelectorAll('.hw-step-wall').length`), raw.walls.length);
      assert.equal(await evaluate(`sdk.renderAnswer(${JSON.stringify(result)},{step:${raw.steps.length}}).querySelectorAll('.hw-step-open').length`), 0);
    }
    for (const [key, solutions] of [["multiple", "2+"], ["none", "0"]]) {
      const result = await evaluate(`sdk.solve(${JSON.stringify(sampleFixtures.shikaku[key])})`);
      contract(result, "shikaku");
      assert.equal(result.solutions, solutions);
      assert.equal(result.rating, null);
      if (key === "multiple") {
        assert.equal(result.engine, "cspuz-fallback");
        assert.equal(result.answerKind, "common");
      }
    }
    console.log("PASS Shikaku count, rating, steps, partial, unknown clues and nonunique");
    const shikakuUrls = (await Promise.all(["own.tsv", "own-extra.tsv"].map(async file =>
      (await readFile(new URL(`../../kits/shikaku-kit/testdata/${file}`, import.meta.url), "utf8"))
        .trim().split(/\r?\n/).map(line => line.split("\t").at(-1))))).flat();
    assert.equal(shikakuUrls.length, 127);
    const shFirst = [], shRating = [];
    for (const url of shikakuUrls) {
      const compared = await evaluate(`(()=>{
        const url=${JSON.stringify(url)};
        const start=performance.now(),first=JSON.parse(dbWasm.solve_url_first(url)),firstMs=performance.now()-start;
        const ratingStart=performance.now(),raw=JSON.parse(dbWasm.solve_url_rating(url)),ratingMs=performance.now()-ratingStart;
        const cspuz=dbCall(dbCspuz,'_solve_problem','https://puzz.link/p?'+url).description;
        return {firstMs,ratingMs,first,raw,unique:cspuz.isUnique,walls:dbEdges(cspuz,'boldWall'),crosses:dbEdges(cspuz,'cross')};
      })()`);
      const {raw, first, walls, crosses} = compared;
      assert.equal(first.solutions, "1", url);
      assert.equal(compared.unique, true, url);
      assert.equal(raw.unsolved, 0, url);
      assert.deepEqual(first.walls, walls, url);
      assert.deepEqual(raw.walls, walls, url);
      assert.deepEqual(first.rects, raw.rects, url);
      const edges = [];
      for (let i=0;i<raw.clues.length;i++) if (i%raw.cols+1<raw.cols) edges.push([i,i+1]);
      for (let i=0;i<raw.clues.length-raw.cols;i++) edges.push([i,i+raw.cols]);
      assert.deepEqual([...walls,...crosses].sort((a,b)=>a-b), edges.map((_, i)=>i), url);
      const owner = Array(raw.clues.length).fill(-1);
      raw.numbers.forEach((cell,id)=>owner[cell]=id);
      const fixed = new Set();
      const knownWalls = new Set();
      for (const step of raw.steps) {
        for (const [cell,id] of step.cells) {
          assert.equal(owner[cell],-1,url);
          owner[cell]=id;
        }
        for (const id of step.rects) { assert.ok(!fixed.has(id),url); fixed.add(id); }
        for (const edge of step.wall) { assert.ok(!knownWalls.has(edge),url); knownWalls.add(edge); }
        assert.ok(step.open.every(i=>crosses.includes(i)), url);
      }
      const startOwner = new Map(raw.numbers.map((cell,id)=>[cell,id]));
      // The kit's initial singleton rectangles and adjacent clues already have walls.
      edges.forEach(([a,b],edge)=>{
        if (startOwner.has(a)&&startOwner.has(b) ||
          [a,b].some(cell=>startOwner.has(cell)&&!fixed.has(startOwner.get(cell)))) knownWalls.add(edge);
      });
      assert.deepEqual([...knownWalls].sort((a,b)=>a-b),walls,url);
      raw.rects.forEach(([x,y,w,h],id)=>{
        assert.ok(w>0&&h>0,url);
        for(let j=y;j<y+h;j++) for(let i=x;i<x+w;i++) assert.equal(owner[j*raw.cols+i],id,url);
        assert.equal(owner.filter(n=>n===id).length,w*h,url);
      });
      assert.ok(owner.every(id=>id>=0),url);
      assert.deepEqual(edges.flatMap(([a,b],i)=>owner[a]!==owner[b]?[i]:[]),walls,url);
      shFirst.push(compared.firstMs);
      shRating.push(compared.ratingMs);
    }
    console.log(`PASS Shikaku: 127 cspuz answers match; first ${timing(shFirst)}; rating ${timing(shRating)}`);
    const nm = await evaluate("renderResults.nurimisaki");
    const nmHard = await evaluate(`sdk.solve(${JSON.stringify(sampleFixtures.nurimisaki.hard)})`);
    for (const result of [nm, nmHard]) {
      contract(result, "nurimisaki");
      assert.equal(result.engine, "kit"); assert.equal(result.solutions, "1");
      assert.equal(result.answerKind, "full"); assert.equal(result.difficultyVersion, 3);
      assert.ok(result.rating >= 1 && result.rating <= 5.99);
      assert.ok(result.stars >= 1 && result.stars <= 5);
      assert.equal(result.stepsPending, false);
      const raw = result.raw;
      // The plain techniques and the local deductions, in display order: by tier.
      assert.equal(raw.techniques.length, 37);
      assert.ok(raw.techniques.every((info, i) => info.rank === i && (i === 0 || raw.techniques[i - 1].tier <= info.tier)));
      assert.ok(raw.steps.every(s => raw.techniques[s.rank].id === s.technique && raw.techniques[s.rank].tier === s.tier));
      // The five basic rules are grouped; a local deduction of tier 1 is a named move, not one of them.
      const basicIds = ["cape_exit", "square", "not_cape", "sight", "black_exists"];
      assert.ok(raw.steps.every(s => s.basic === basicIds.includes(s.technique)));
      assert.ok(raw.steps.some(s => s.basic) && raw.steps.some(s => !s.basic));
      assert.deepEqual(raw.techniques.slice(0, 9).map(info => info.id),
        [...basicIds, "hole_two", "white_bend", "double_hit", "unavoidable_hit"]);
      assert.deepEqual(raw.techniques.slice(-3).map(info => [info.id, info.rank]),
        [["trial", 34], ["nested_trial", 35], ["case_split", 36]]);
      assert.equal(raw.steps_pending, false);
      // A read names its rounds and what it runs into; a refuted trial names only the latter.
      assert.ok(raw.steps.every(s => !s.rounds || s.end !== null));
      assert.ok(raw.steps.every(s => s.end === null || s.assumed.length >= 1));
      assert.ok(raw.steps.every(s => (s.depth === null) === (s.tier < 6)));
      assert.ok(raw.steps.every(s => (s.cases === null) === (s.technique !== "case_split")));
      assert.equal(raw.steps.length, raw.step_count);
      assert.deepEqual(raw.steps.flatMap(s => s.black).sort((a,b)=>a-b), raw.black);
      assert.ok(raw.steps.every(s => s.white.every(cell => !raw.black.includes(cell))));
      assert.equal(raw.top_technique.rank, Math.max(...raw.steps.map(s => s.rank)));
      const drawings = await evaluate(`(()=>{
        const r=${JSON.stringify(result)}, steps=r.raw.steps;
        const show=step=>sdk.renderAnswer(r,{step});
        const answer=show(), start=show(0), middle=show(Math.ceil(steps.length/2)), end=show(steps.length);
        return {svg:answer instanceof SVGSVGElement, answer:answer.querySelectorAll('.hw-step-black').length,
          start:start.querySelectorAll('.hw-step-black,.hw-step-white').length,
          end:end.querySelectorAll('.hw-step-black').length,
          current:!!middle.querySelector('[fill*="--hw-step-current-stroke"]')};
      })()`);
      assert.deepEqual(drawings, {svg:true, answer:raw.black.length, start:0, end:raw.black.length, current:true});
    }
    const nmTrialAt = nmHard.raw.steps.findIndex(s => s.assumed.length) + 1;
    assert.ok(nmTrialAt > 0);
    assert.ok(await evaluate(`sdk.renderAnswer(${JSON.stringify(nmHard)}, {step:${nmTrialAt}}).querySelector('rect.hw-step-assumption[stroke-dasharray]')!==null`));
    // A read draws what the assumption would force, faintly, on cells that stay undecided.
    const nmReadAt = nmHard.raw.steps.findIndex(s => s.rounds && s.chain.length) + 1;
    assert.ok(nmReadAt > 0);
    const nmRead = nmHard.raw.steps[nmReadAt - 1];
    const nmDecided = new Set([...nmRead.black, ...nmRead.white]);
    assert.equal(await evaluate(`sdk.renderAnswer(${JSON.stringify(nmHard)}, {step:${nmReadAt}}).querySelectorAll('.hw-step-chain').length`),
      nmRead.chain.filter(mark => !nmDecided.has(mark.cell)).length);
    assert.equal(await evaluate(`sdk.renderAnswer(${JSON.stringify(nmHard)}, {step:${nmReadAt}}).querySelectorAll('rect.hw-step-assumption').length`), nmRead.assumed.length);
    // The longer run for the steps starts only for a board the default limits left open, and only
    // when asked for: a board solved by default has one partial result even with steps: true.
    const stepsNM = await evaluate(`(async()=>{
      const parts=[];const final=await sdk.solve(${JSON.stringify(sampleFixtures.nurimisaki.hard)},{steps:true,onPartial:r=>parts.push(r)});
      return {parts:parts.length,pending:parts.map(r=>r.stepsPending),final};
    })()`);
    assert.deepEqual([stepsNM.parts, stepsNM.pending], [1, [false]]);
    assert.deepEqual(stepsNM.final.raw, nmHard.raw);
    // The worker's steps request returns the same answer and a full step list.
    const workerSteps = await evaluate(`(async()=>{
      const {createWorker}=await import(${JSON.stringify(base+"sdk/worker.js")});
      return new Promise((resolve,reject)=>{
        const w=createWorker(${JSON.stringify(base+"worker.js")});
        w.onmessage=e=>{w.terminate();resolve(JSON.parse(e.data.json));};
        w.onerror=e=>{w.terminate();reject(new Error(e.message));};
        w.postMessage({id:1,url:${JSON.stringify(sampleFixtures.nurimisaki.hard)},steps:true});
      });
    })()`);
    assert.equal(workerSteps.solved, true);
    assert.deepEqual(workerSteps.black, nmHard.raw.black);
    assert.equal(workerSteps.steps.length, workerSteps.step_count);
    // Merging keeps the rating and takes the steps only when the answers agree.
    const merged = await evaluate(`(async()=>{
      const {mergeSteps}=await import(${JSON.stringify(base+"sdk/solver.js")});
      const stuck={status:'ok',engine:'kit',raw:{kind:'nurimisaki',solutions:'1',black:[1,5],rating_hundredths:480,
        difficulty_version:3,unsolved:7,steps:null,techniques:null,top_technique:null,tier:7,step_count:3,steps_pending:true}};
      const more=black=>({status:'ok',raw:{solved:true,black,steps:[{technique:'case_split',rank:36}],techniques:[{id:'case_split',rank:36}],
        top_technique:{id:'case_split',rank:36},tier:8,step_count:1}});
      return {good:mergeSteps(stuck,more([1,5])).raw,bad:mergeSteps(stuck,more([1,6])).raw,
        failed:mergeSteps(stuck,{status:'ok',raw:{solved:false,black:[]}}).raw,aborted:mergeSteps(stuck,{status:'aborted',raw:{}}).raw};
    })()`);
    assert.deepEqual([merged.good.steps_pending, merged.good.unsolved, merged.good.tier, merged.good.steps.length,
      merged.good.rating_hundredths, merged.good.steps_failed], [false, 0, 8, 1, 480, undefined]);
    // The rating and its model version stay those of the first stage, whichever way the steps came.
    assert.deepEqual([merged.good.difficulty_version, merged.good.top_technique.rank, merged.bad.difficulty_version], [3, 36, 3]);
    for (const raw of [merged.bad, merged.failed, merged.aborted]) {
      assert.deepEqual([raw.steps_pending, raw.steps_failed, raw.unsolved, raw.steps, raw.rating_hundredths], [false, true, 7, null, 480]);
    }
    const stagedNM = await evaluate(`(async()=>{
      const parts=[];const final=await sdk.solve(${JSON.stringify(samples.nurimisaki)},{onPartial:r=>parts.push(r)});
      return {parts,final};
    })()`);
    assert.equal(stagedNM.parts.length,1);
    const nmPart = stagedNM.parts[0];
    contract(nmPart,"nurimisaki");
    assert.equal(nmPart.ratingPending,true); assert.equal(nmPart.rating,null);
    assert.equal(nmPart.solutions,"1"); assert.equal(nmPart.answerKind,"full");
    assert.deepEqual(nmPart.raw.black,nm.raw.black); assert.equal(nmPart.raw.steps,null);
    assert.equal(stagedNM.final.ratingPending,false); assert.deepEqual(stagedNM.final.raw,nm.raw);
    const multiNM = await evaluate(`sdk.solve(${JSON.stringify(sampleFixtures.nurimisaki.multiple)})`);
    contract(multiNM,"nurimisaki");
    assert.equal(multiNM.solutions,"2+"); assert.equal(multiNM.rating,null);
    assert.equal(multiNM.engine,"cspuz-fallback"); assert.equal(multiNM.answerKind,"common");
    assert.ok(multiNM.raw.board); assert.deepEqual(multiNM.raw.black,[]);
    assert.ok(await evaluate(`sdk.renderAnswer(${JSON.stringify(multiNM)}) instanceof SVGSVGElement`));
    const noNM = await evaluate(`sdk.solve(${JSON.stringify(sampleFixtures.nurimisaki.none)})`);
    contract(noNM,"nurimisaki"); assert.equal(noNM.solutions,"0"); assert.equal(noNM.rating,null);
    assert.equal(noNM.engine,"kit");
    assert.equal(await evaluate(`(async()=>{
      const {cspuzQuery}=await import(${JSON.stringify(base+"sdk/kinds.js")});
      return cspuzQuery(${JSON.stringify(samples.nurimisaki)},"nurimisaki");
    })()`), samples.nurimisaki.split("?")[1]);
    assert.ok(await evaluate(`(async()=>{
      const {mergeFallback,fallbackReason}=await import(${JSON.stringify(base+"sdk/solver.js")});
      const kit={status:"ok",engine:"kit",raw:{...${JSON.stringify(nm.raw)},solutions:"?",status:"STOPPED"}};
      const common=${JSON.stringify(multiNM)};
      const no={...common,solutions:"0",answerKind:null};
      const failed={status:"error",raw:{}};
      const fields=["rating_hundredths","top_technique","tier","step_count","unsolved","techniques","steps"];
      return [common,no].every(f=>{
        const merged=mergeFallback(kit,f,"undetermined");
        return merged.engine==="cspuz-fallback"&&merged.solutions===f.solutions&&
          merged.raw.black.length===0&&fields.every(key=>merged.raw[key]===null);
      })&&mergeFallback(kit,failed,"undetermined").raw.rating_hundredths==null&&
        fallbackReason({status:"ok",raw:{...kit.raw,status:"COMPLETED",solutions:"1",unknown:0,unsolved:4}})===null;
    })()`));
    console.log("PASS SDK Nurimisaki: easy and trial, unique and nonunique, two stages, CSS-free steps and cspuz common board");

    const hashi = await evaluate("renderResults.hashi");
    contract(hashi, "hashi");
    assert.equal(hashi.engine, "kit"); assert.equal(hashi.solutions, "1");
    assert.equal(hashi.answerKind, "full"); assert.equal(hashi.difficultyVersion, 3);
    assert.deepEqual(hashi.displayName, {ja: "橋をかけろ", en: "Hashiwokakero"});
    assert.equal(typeof hashi.raw.top_technique.code, "string");
    assert.ok(hashi.raw.bridges.length > 0);
    assert.ok(Number.isInteger(hashi.raw.step_count));
    function checkHashiSteps(result) {
      const raw = result.raw;
      assert.equal(raw.steps.length, raw.step_count);
      assert.equal(typeof raw.hashi_solver_stars, "number");
      assert.equal(typeof raw.hashi_solver_lookahead_stars, "number");
      const sum = new Map();
      for (const step of raw.steps) {
        for (const bridge of step.bridges) {
          const key = bridge.slice(0, 4).join(",");
          sum.set(key, (sum.get(key) ?? 0) + bridge[4]);
        }
      }
      assert.deepEqual(sum, new Map(raw.bridges.map(b => [b.slice(0, 4).join(","), b[4]])));
    }
    checkHashiSteps(hashi);
    assert.equal(await evaluate(`(()=>{
      const result=renderResults.hashi, steps=result.raw.steps;
      const at=steps.findIndex(s=>s.bridges.length)+1;
      const first=sdk.renderAnswer(result,{step:0}), middle=sdk.renderAnswer(result,{step:at});
      const last=sdk.renderAnswer(result,{step:steps.length}), answer=sdk.renderAnswer(result);
      return first.querySelectorAll('line').length===0 &&
        middle.querySelector('line[stroke*="--hw-step-current-stroke"]')!==null &&
        last.querySelectorAll('line').length===answer.querySelectorAll('line').length;
    })()`), true);
    assert.equal(await evaluate(`(()=>{
      const svg=sdk.renderAnswer(renderResults.hashi),raw=renderResults.hashi.raw;
      const lines=[...svg.querySelectorAll('line')];
      return svg instanceof SVGSVGElement&&svg.querySelectorAll('circle').length===raw.islands.length&&
        lines.length===raw.bridges.reduce((n,b)=>n+b[4],0)&&
        lines.every(l=>l.getAttribute('stroke')==='#008000'&&
          !!(l.compareDocumentPosition(svg.querySelector('circle'))&Node.DOCUMENT_POSITION_FOLLOWING));
    })()`), true);
    for (const name of ["hashikake", "bridges"]) {
      const url = `https://puzz.link/p?${name}/5/5/3h42q12h2g22g`;
      assert.equal(await evaluate(`sdk.supportedKind(${JSON.stringify(url)})`), "hashi");
      const other = await evaluate(`sdk.solve(${JSON.stringify(url)})`);
      contract(other, "hashi");
      assert.equal(other.engine, "kit"); assert.equal(other.solutions, "1");
      assert.equal(other.rating, hashi.rating); assert.deepEqual(other.raw, hashi.raw);
    }
    const stagedHashi = await evaluate(`(async()=>{
      const parts=[];const final=await sdk.solve(${JSON.stringify(samples.hashi)},{onPartial:r=>parts.push(r)});
      return {parts,final};
    })()`);
    assert.equal(stagedHashi.parts.length, 1);
    const hashiPart = stagedHashi.parts[0];
    contract(hashiPart, "hashi");
    assert.equal(hashiPart.ratingPending, true); assert.equal(hashiPart.rating, null);
    assert.equal(hashiPart.solutions, "1"); assert.equal(hashiPart.answerKind, "full");
    assert.deepEqual(hashiPart.raw.bridges, hashi.raw.bridges);
    assert.equal(hashiPart.raw.steps, null);
    assert.equal(hashiPart.raw.hashi_solver_stars, null);
    assert.equal(stagedHashi.final.ratingPending, false);
    assert.deepEqual(stagedHashi.final.raw, hashi.raw);
    const unnumberedHashi = await evaluate("sdk.solve('p?hashi/5/5/1i.l1h3j1k')");
    contract(unnumberedHashi, "hashi");
    assert.equal(unnumberedHashi.solutions, "1"); assert.equal(unnumberedHashi.answerKind, "full");
    checkHashiSteps(unnumberedHashi);
    // 手筋優先の判定でも仮定(先読み)の手が出る自作の盤面。
    const trialHashi = await evaluate("sdk.solve('p?hashi/6/6/l2g1g2m4i5m2g.g2g')");
    checkHashiSteps(trialHashi);
    const trialAt = trialHashi.raw.steps.findIndex(s => s.trial) + 1;
    assert.ok(trialAt > 0);
    assert.equal(trialHashi.raw.steps[trialAt - 1].trial.rows[0].kind, "start");
    assert.ok(await evaluate(`sdk.renderAnswer(${JSON.stringify(trialHashi)}, {step:${trialAt}}).querySelector('path[stroke*="--hw-step-assume"]')!==null`));
    assert.equal(await evaluate(`(()=>{
      const svg=sdk.renderAnswer(${JSON.stringify(unnumberedHashi)});
      return svg instanceof SVGSVGElement&&svg.querySelectorAll('circle').length>svg.querySelectorAll('text').length;
    })()`), true);
    const noHashi = await evaluate("sdk.solve('p?hashi/3/1/1g2')");
    contract(noHashi, "hashi"); assert.equal(noHashi.solutions, "0"); assert.equal(noHashi.rating, null);
    assert.equal(await evaluate(`sdk.renderAnswer(${JSON.stringify(noHashi)}).querySelectorAll('line').length`), 0);
    const multipleHashi = await evaluate("sdk.solve('p?hashi/3/3/3g3i3g3')");
    contract(multipleHashi, "hashi");
    assert.equal(multipleHashi.solutions, "2+"); assert.equal(multipleHashi.rating, null);
    assert.equal(multipleHashi.engine, "cspuz-fallback"); assert.equal(multipleHashi.answerKind, "common");
    assert.ok(multipleHashi.raw.board); assert.equal(multipleHashi.raw.example, undefined);
    assert.equal(await evaluate(`sdk.renderAnswer(${JSON.stringify(multipleHashi)}) instanceof SVGSVGElement`), true);
    assert.equal((await evaluate("sdk.solve('p?hashi/broken')")).status, "invalid");
    const variantHashi = await evaluate("sdk.solve('p?hashi/v:/5/5/3h42q12h2g22g')");
    assert.equal(variantHashi.status, "invalid"); assert.equal(variantHashi.rating, null);
    console.log("PASS SDK Hashiwokakero: rated unique solution, aliases, two-stage result, unnumbered island, no solution, common bridges and invalid URL");
    assert.equal(plain.difficultyVersion, 10);
    assert.equal(plain.rating, 2.24);
    assert.deepEqual(plain.raw.top_technique, {level: 2, key: "standard", extent: 6});
    const easyHeyawake = await evaluate("sdk.solve('p?heyawake/2/1/00')");
    contract(easyHeyawake, "heyawake");
    assert.equal(easyHeyawake.difficultyVersion, 10);
    // 1 部屋で数字 0 の盤面は解くところがないので、下限(1.00)になる。
    assert.equal(easyHeyawake.rating, 1.00);
    assert.deepEqual(easyHeyawake.raw.top_technique, {level: 1, key: "basic", extent: 0});
    assert.equal(easyHeyawake.ratingPending, false); assert.equal(easyHeyawake.raw.rating_pending, false);
    const stepSVG = await evaluate(`(async()=>{
      let partial;
      const r=await sdk.solve('p?heyawake/2/1/g10',{onPartial:p=>{partial=p}});
      const render=(step)=>sdk.renderAnswer(r,{step});
      const marks=svg=>[...svg.querySelectorAll('.hw-step-black,.hw-step-white')].map(el=>
        el.matches('.hw-step-black')
          ? [Math.floor(el.getAttribute('x')/40),Math.floor(el.getAttribute('y')/40),1]
          : [Math.floor(el.getAttribute('cx')/40),Math.floor(el.getAttribute('cy')/40),0]);
      return {
        hasPartialSteps:Object.hasOwn(partial.raw,'steps'), count:r.raw.steps.length,
        unchanged:sdk.renderAnswer(r).outerHTML===sdk.renderAnswer(partial).outerHTML,
        initial:marks(render(0)), last:marks(render(r.raw.steps.length)),
        answer:[...r.raw.blacks.map(p=>[...p,1]),...r.raw.whites.map(p=>[...p,0])],
      };
    })()`);
    assert.equal(stepSVG.hasPartialSteps, false);
    assert.ok(stepSVG.count > 0);
    assert.equal(stepSVG.unchanged, true);
    assert.deepEqual(stepSVG.initial, []);
    assert.deepEqual(stepSVG.last, stepSVG.answer);
    console.log("PASS SDK Heyawake: optional human steps, unchanged answer SVG, empty and final step SVGs");
    // Heyawake hands over the answer and the solution count first (onPartial); the rating comes with the resolved result.
    const staged = await evaluate(`(async()=>{
      const parts=[];
      const final=await sdk.solve('https://puzz.link/p?heyawake/6/6/aa66aapv0fu0g2i3k',{onPartial:r=>parts.push({...r,svg:sdk.renderAnswer(r) instanceof SVGSVGElement})});
      return {parts,final};
    })()`);
    assert.equal(staged.parts.length, 1);
    const [part] = staged.parts;
    assert.equal(part.kind, "heyawake"); assert.equal(part.status, "ok"); assert.equal(part.engine, "kit");
    assert.equal(part.solutions, "1"); assert.equal(part.answerKind, "full"); assert.equal(part.svg, true);
    assert.equal(part.rating, null); assert.equal(part.stars, null); assert.equal(part.ratingPending, true);
    assert.deepEqual(part.raw.blacks, staged.final.raw.blacks); assert.deepEqual(part.raw.whites, staged.final.raw.whites);
    contract(staged.final, "heyawake");
    assert.deepEqual({ ...staged.final, elapsedMs: 0 }, { ...plain, elapsedMs: 0 });
    // Nothing early when the kit's answer does not stand on its own, and a throwing callback changes nothing.
    assert.equal(await evaluate(`(async()=>{let n=0;await sdk.solve('p?heyawake/2/1/0g',{onPartial:()=>n++});return n})()`), 0);
    assert.equal(await evaluate(`(async()=>{let n=0;await sdk.solve(${JSON.stringify(samples.sudoku)},{onPartial:()=>n++});return n})()`), 0);
    assert.equal((await evaluate("sdk.solve('p?heyawake/2/1/00',{onPartial(){throw new Error('x')}})")).rating, 1.00);
    const multipleHeyawake = await evaluate("sdk.solve('p?heyawake/2/1/0g')");
    contract(multipleHeyawake, "heyawake");
    assert.equal(multipleHeyawake.solutions, "2+");
    assert.equal(multipleHeyawake.raw.top_technique, null);
    // A puzz.link variant flag (v:) means extra rules the URL does not carry, so it is not solved as plain Heyawake.
    const variant = await evaluate("sdk.solve('https://puzz.link/p?heyawake/v:/6/6/aa66aapv0fu0g2i3k')");
    assert.notEqual(variant.status, "ok"); assert.equal(variant.rating, null);
    for (const options of [{ engine: "invalid" }, { threads: 0 }]) {
      assert.equal((await evaluate(`sdk.solve('p?numlin/2/2/1h1',${JSON.stringify(options)})`)).status, "invalid");
    }
    for (const url of ["p?numlin/2/2/1221", "p?numlin/5/5/3i23l21o1g", "p?sudoku/4/4/1u", "p?slither/1/1/0"]) {
      const result = await evaluate(`sdk.solve(${JSON.stringify(url)})`);
      contract(result, result.kind); assert.notEqual(result.solutions, "1"); assert.equal(result.rating, null);
      assert.equal(await evaluate(`sdk.renderAnswer(${JSON.stringify(result)}) instanceof SVGSVGElement`), true);
    }
    console.log("PASS unsupported/invalid inputs and null ratings for non-unique solutions");

    for (const url of [samples.sudoku, samples.numlin]) {
      const result = await evaluate(`(async()=>{
        const c=new AbortController();const p=sdk.solve(${JSON.stringify(url)},{signal:c.signal});c.abort();return p;
      })()`);
      assert.equal(result.status, "aborted");
      assert.equal(await evaluate(`sdk.renderAnswer(${JSON.stringify(result)})`), null);
      contract(await evaluate(`sdk.solve(${JSON.stringify(url)})`), result.kind);
      const replaced = await evaluate(`(async()=>{
        const first=sdk.solve(${JSON.stringify(url)});const second=sdk.solve(${JSON.stringify(samples.akari)});
        return {first:await first,second:await second};
      })()`);
      assert.equal(replaced.first.status, "aborted"); contract(replaced.second, "akari");
    }
    assert.equal(await evaluate(`(async()=>{const c=new AbortController();c.abort();const n=testWorkers.length;
      const r=await sdk.solve(${JSON.stringify(samples.sudoku)},{signal:c.signal});return r.status==='aborted'&&testWorkers.length===n})()`), true);
    assert.equal(await evaluate("blobs.size"), 0);
    console.log("PASS abort, superseding solve, fresh worker restart, pre-abort and blob cleanup");

    // Discard the cached worker, then force an actual module import failure without changing server files.
    await evaluate(`(async()=>{const c=new AbortController();const p=sdk.solve(${JSON.stringify(samples.sudoku)},{signal:c.signal});c.abort();await p})()`);
    const loadFailure = await evaluate(`(async()=>{
      const create=URL.createObjectURL;
      URL.createObjectURL=()=>create(new Blob([${JSON.stringify(`import ${JSON.stringify(base + "missing-worker.js")};`)}],{type:'text/javascript'}));
      try{return await sdk.solve(${JSON.stringify(samples.sudoku)})}finally{URL.createObjectURL=create}
    })()`);
    // A kit worker failure is rescued by cspuz when the cspuz worker is still alive.
    if (loadFailure.status === "ok") {
      assert.equal(loadFailure.engine, "cspuz-fallback"); assert.equal(loadFailure.solutions, "1");
      assert.equal(loadFailure.rating, null);
    } else {
      assert.equal(loadFailure.status, "error");
      assert.equal(await evaluate(`sdk.renderAnswer(${JSON.stringify(loadFailure)})`), null);
    }
    contract(await evaluate(`sdk.solve(${JSON.stringify(samples.sudoku)})`), "sudoku");
    assert.equal(await evaluate("blobs.size"), 0);
    console.log("PASS worker load failure returns error, releases blob, and recovers");

    for (const [kind, url] of Object.entries(cspuzFixtures.unique)) {
      const r = await evaluate(`sdk.solve(${JSON.stringify(url)})`);
      contract(r, kind);
      assert.equal(r.engine, "cspuz"); assert.equal(r.solutions, "1"); assert.equal(r.answerKind, "full");
      const rendered = await evaluate(`(()=>{
        const r=${JSON.stringify(r)},svg=sdk.renderAnswer(r);document.querySelector('#board').replaceChildren(svg);
        const doc=document.implementation.createHTMLDocument('');
        const other=sdk.renderAnswer(r,{doc,labels:{answer:'解答'}});
        return {svg:svg instanceof SVGSVGElement,viewBox:svg.getAttribute('viewBox'),
          background:svg.firstElementChild.getAttribute('fill'),label:other.getAttribute('aria-label'),
          doc:other.ownerDocument===doc&&[...other.querySelectorAll('*')].every(n=>n.ownerDocument===doc),
          text:[...svg.querySelectorAll('text')].every(n=>n.hasAttribute('font-size')&&!n.hasAttribute('style'))};
      })()`);
      assert.equal(rendered.svg, true); assert.equal(rendered.background, "#fff");
      assert.match(rendered.viewBox, /^0 0 \d+ \d+$/);
      assert.equal(rendered.label, "解答"); assert.equal(rendered.doc, true); assert.equal(rendered.text, true);
      console.log(`PASS cspuz cross-origin ${kind}: unique, full, SVG`);
    }
    for (const [key, url] of Object.entries(cspuzFixtures.multiple)) {
      const r = await evaluate(`sdk.solve(${JSON.stringify(url)})`);
      contract(r, r.kind); assert.equal(r.solutions, "2+");
      assert.equal(r.answerKind, key === "enumerable" ? "example" : "common");
      assert.equal(!!r.raw.example, key === "enumerable");
      if (key === "enumerable") {
        assert.equal(await evaluate(`(()=>{
          const r=${JSON.stringify(r)},svg=sdk.renderAnswer(r);
          const clues=r.raw.board.data.filter(d=>d.item.kind==='text');
          return clues.length>0&&clues.every(d=>[...svg.querySelectorAll('text')].some(n=>n.textContent===d.item.data))&&
            svg.querySelector('g').children.length>r.raw.example.data.length;
        })()`),true,"Enumerated answer must include common clues and grid");
      }
      assert.equal(await evaluate(`sdk.renderAnswer(${JSON.stringify(r)}) instanceof SVGSVGElement`), true);
    }
    const noAnswer = await evaluate(`sdk.solve(${JSON.stringify(cspuzFixtures.unsatisfiable)})`);
    contract(noAnswer, "heyawake"); assert.equal(noAnswer.solutions, "0"); assert.equal(noAnswer.answerKind, null);
    assert.equal(await evaluate(`sdk.renderAnswer(${JSON.stringify(noAnswer)}).getAttribute('aria-label')`), "Problem");
    assert.equal((await evaluate("sdk.solve('p?heyawake/broken')")).status, "invalid");
    for (const [alias, url, kind] of [
      ["slitherlink", samples.slitherlink.replace('slither/', 'slitherlink/'), "slitherlink"],
      ["yajirin", samples.yajilin.replace('yajilin/', 'yajirin/'), "yajilin"],
    ]) {
      const r=await evaluate(`sdk.solve(${JSON.stringify(url)})`);
      contract(r, kind); assert.equal(r.engine, "cspuz"); assert.equal(r.solutions, "1", alias);
    }
    // Sendai-Miyagi races two backend variants (models) in two workers; every variant gives the same board.
    const sendaiUrl = "https://puzz.link/p?sendai/3/2/002";
    for (let round = 0; round < 3; round++) {
      const r = await evaluate(`sdk.solve(${JSON.stringify(sendaiUrl)})`);
      contract(r, "sendai"); assert.equal(r.engine, "cspuz"); assert.equal(r.solutions, "1"); assert.equal(r.answerKind, "full");
      assert.ok([0, 1].includes(r.raw.variant), `sendai variant ${r.raw.variant}`);
    }
    const sendaiVariants = await evaluate(`(async()=>{
      const module=await (await import(${JSON.stringify(base+"numlin/cspuz_solver_backend.js")})).default();
      const {callCspuz}=await import(${JSON.stringify(base+"sdk/cspuz-api.js")});
      const plain=JSON.stringify(callCspuz(module,'_solve_problem',${JSON.stringify(sendaiUrl)}));
      const other=${JSON.stringify(cspuzFixtures.unique.hitori)};
      return {unique:JSON.parse(plain).description.isUnique,
        same:[0,1,2,3].every(v=>JSON.stringify(callCspuz(module,'_solve_problem_variant',${JSON.stringify(sendaiUrl)},v))===plain),
        ignored:JSON.stringify(callCspuz(module,'_solve_problem_variant',other,1))===JSON.stringify(callCspuz(module,'_solve_problem',other))};
    })()`);
    assert.deepEqual(sendaiVariants, { unique: true, same: true, ignored: true });
    const sendaiAbort = await evaluate(`(async()=>{
      const controller=new AbortController();const pending=sdk.solve(${JSON.stringify(sendaiUrl)},{signal:controller.signal});
      controller.abort();const aborted=await pending;const again=await sdk.solve(${JSON.stringify(sendaiUrl)});
      return [aborted.status,again.status,again.solutions];
    })()`);
    assert.deepEqual(sendaiAbort, ["aborted", "ok", "1"]);
    console.log("PASS cspuz Sendai-Miyagi: two variants raced, same board from every variant, abort and recovery");
    const rendererCoverage = await evaluate(`(async()=>{
      const {cspuzBoardSVG}=await import(${JSON.stringify(base + "cspuz-board.js")});
      const textItems=[undefined,'upperLeft','upperRight','lowerLeft','lowerRight','center'].flatMap(pos=>
        [undefined,0,0.75,1.5].map(size=>({kind:'text',data:'<&>',pos,size})));
      const cells=['dot','block','square','triangle','fill','circle','filledCircle','smallCircle','smallFilledCircle','middleFilledCircle',
        ...['sideArrow','arrow','pencil','firefly'].flatMap(p=>['Up','Down','Left','Right'].map(d=>p+d)),
        ...['UpperLeft','UpperRight','LowerLeft','LowerRight'].map(d=>'abolo'+d),
        'slash','backslash','dottedSlash','dottedBackslash','plus','dottedHorizontalWall','dottedVerticalWall',
        ...['Unknown','Ul','Ur','Dl','Dr','UlDr','UrDl'].map(d=>'firewalkCell'+d),
        ...textItems,
        {kind:'compass',up:1,down:2,left:3,right:4},
        ...[[1],[1,2],[1,2,3],[-2,2,3,4]].map(value=>({kind:'tapaClue',value})),
        {kind:'sudokuCandidateSet',size:3,values:[1,5,9]},
        {kind:'sudokuForbiddenCandidateMarker',size:3,values:[1,5,9]},
        ...['up','down','left','right'].map(dot=>({kind:'firefly',dot,value:2})),
        ...['thermo','arrow','regionBorder'].map(kind=>({kind,cells:[{y:1,x:3},{y:3,x:3}]})),
        {kind:'lineTo',destY:2,destX:2}];
      const edges=['line','dottedLine','doubleLine','wall','boldWall','dottedWall','bar','cross',
        'smallCircle','smallFilledCircle','middleFilledCircle','circle','filledCircle',...textItems,
        {kind:'lineTo',destY:2,destX:2}];
      const board=(data=[],defaultStyle='empty')=>({kind:'grid',height:2,width:3,defaultStyle,data});
      const render=(item,y=1,x=1)=>cspuzBoardSVG(board([{y,x,color:'#123456',item}]));
      const check=(condition,message)=>{if(!condition)throw Error(message)};
      const attrs=(node,expected)=>{
        for(const [name,value] of Object.entries(expected)) {
          check(node?.getAttribute(name)===String(value),'Wrong '+name+': '+node?.outerHTML);
        }
      };
      const checkItem=(item,y,x)=>{
        const svg=render(item,y,x);
        check(svg instanceof SVGSVGElement&&!!svg.querySelector('g')?.querySelector('rect,circle,line,polygon,text'),
          'Missing item '+JSON.stringify({item,y,x}));
        for(const text of svg.querySelectorAll('text')) {
          check(text.children.length===0&&text.hasAttribute('font-size')&&!text.hasAttribute('style'),'Unsafe or CSS-dependent text');
        }
        if(item.kind==='text') {
          const unit=(y&1)===(x&1)&&(y&1)===0?21:30;
          const offsets={upperLeft:[-0.25,-0.25],upperRight:[-0.25,0.25],lowerLeft:[0.25,-0.25],lowerRight:[0.25,0.25]};
          const [dy,dx]=offsets[item.pos]??[0,0];
          attrs(svg.querySelector('text'),{x:30+15*x+unit*dx,y:30+15*y+unit*dy,
            'font-size':unit*(item.pos?0.5:0.8)*(item.size??1),fill:'#123456'});
          check(svg.querySelector('text').textContent==='<&>','Unsafe text');
        }
      };
      let count=0;
      for(const item of cells) for(const [y,x] of [[1,1],[0,0],[-1,-1],[-2,-2]]) {
        checkItem(item,y,x);
        count++;
      }
      for(const item of edges) for(const [y,x] of [[1,2],[2,1]]) {
        checkItem(item,y,x);count++;
      }
      attrs(render('block').querySelector('g rect'),{x:33,y:33,width:24,height:24});
      attrs(render('middleFilledCircle',0,0).querySelector('circle'),{cx:30,cy:30,r:6,fill:'#123456'});
      attrs(render('bar',2,1).querySelector('g rect'),{x:36,y:57,width:18,height:6,stroke:'black','stroke-width':1});
      attrs(render('bar',1,2).querySelector('g rect'),{x:57,y:36,width:6,height:18,stroke:'black','stroke-width':1});
      const firewalk=render('firewalkCellUnknown').querySelector('g');
      check(firewalk.querySelectorAll('polygon').length===1&&firewalk.querySelectorAll('line').length===0,'Unknown firewalk');
      attrs(firewalk.querySelector('polygon'),{points:'37.5,45 45,37.5 52.5,45 45,52.5',fill:'#ffe0e0'});
      const forbidden=render({kind:'sudokuForbiddenCandidateMarker',size:3,values:[1,5,9]});
      check(forbidden.querySelectorAll('text').length===3&&forbidden.querySelectorAll('line').length===6,'Forbidden candidates');
      attrs(forbidden.querySelector('text'),{x:35,y:35,'font-size':9,fill:'#123456'});
      attrs(forbidden.querySelector('line'),{x1:32,y1:32,x2:38,y2:38,stroke:'red','stroke-width':1});
      for(const [y,x,unit] of [[1,1,30],[0,0,21]]) {
        const thermo=render({kind:'thermo',cells:[{y:1,x:3},{y:3,x:3}]},y,x);
        attrs(thermo.querySelector('circle'),{cx:30+15*x,cy:30+15*y,r:unit*0.38,'stroke-width':3,fill:'#123456'});
        const lines=thermo.querySelectorAll('line');
        check(lines.length===2,'Thermo path');
        attrs(lines[1],{x1:30+unit*1.5,y1:30+unit/2,x2:30+unit*1.5,y2:30+unit*1.5,
          'stroke-width':unit*0.25,'stroke-linecap':'round'});
      }
      for(const cells of [[],[{y:1,x:3}],[{y:1,x:3},{y:3,x:3}],[{y:1,x:1}]]) {
        const arrow=render({kind:'arrow',cells});
        attrs(arrow.querySelector('circle'),{cx:45,cy:45,r:12,fill:'none','stroke-width':3});
        check(arrow.querySelectorAll('line').length===cells.length+(cells.length?2:0),'Arrow path/head');
        check(!/NaN|Infinity/.test(arrow.outerHTML),'Degenerate arrow');
        if(cells.length&&cells[0].x===3)attrs(arrow.querySelector('line'),{x1:57,y1:45,x2:75,y2:45,'stroke-width':3,'stroke-linecap':'round'});
        if(cells.length===2) {
          const head=arrow.querySelectorAll('line')[2],scale=30*0.4*Math.sqrt(0.5);
          check(Math.abs(Number(head.getAttribute('x2'))-(75+scale))<1e-10&&
            Math.abs(Number(head.getAttribute('y2'))-(75-scale))<1e-10,'Arrow head geometry');
        }
      }
      const region=render({kind:'regionBorder',cells:[{y:1,x:1},{y:1,x:3}]});
      check(region.querySelectorAll('line').length===6,'Region must omit shared borders');
      attrs(region.querySelector('line'),{x1:33,y1:33,x2:57,y2:33,stroke:'#123456','stroke-width':1,'stroke-dasharray':'4,2.6666666666666665'});
      for(const item of ['futureItem','firewalkCellFuture',{kind:'futureItem'},null,42]) {
        for(const [y,x] of [[1,1],[0,0],[1,2]]) {
          const svg=cspuzBoardSVG(board([{y,x,color:'black',item},{y:1,x:1,color:'black',item:'dot'}],'outer_grid'));
          check(svg.querySelector('g').children.length===5,'Unknown item must be ignored');
        }
      }
      const valid=board();
      for(const invalid of [null,{}, {...valid,kind:'other'},{...valid,height:0},{...valid,width:1.5},
        {...valid,data:null},{...valid,data:[null]},{...valid,data:[{y:NaN,x:1,item:'dot'}]}]) {
        check(cspuzBoardSVG(invalid)===null,'Invalid board');
      }
      check(cspuzBoardSVG(valid,{example:{...valid,width:4}})===null,'Mismatched example');
      const doc=document.implementation.createHTMLDocument('');
      const common=board([{y:1,x:1,color:'black',item:{kind:'text',data:'clue'}}],'outer_grid');
      const example=board([{y:1,x:1,color:'green',item:'fill'}]);
      const layered=cspuzBoardSVG(common,{doc,labels:{answer:'解答'},example});
      attrs(layered,{viewBox:'0 0 150 120',width:150,height:120,'aria-label':'解答'});
      attrs(layered.firstElementChild,{fill:'#fff',width:150,height:120});
      check(layered.ownerDocument===doc&&[...layered.querySelectorAll('*')].every(n=>n.ownerDocument===doc),'Custom document');
      check(layered.querySelector('g').children[0].tagName==='rect'&&layered.querySelector('g').children[1].textContent==='clue','Example/common layer order');
      attrs(cspuzBoardSVG({...valid,hasAnswer:false},{labels:{problem:'問題'}}),{'aria-label':'問題'});
      const styles={};
      for(const defaultStyle of ['outer_grid','grid','dots','empty']){
        const svg=cspuzBoardSVG({kind:'grid',height:2,width:3,defaultStyle,data:[]});
        styles[defaultStyle]=svg.querySelector('g').children.length;
      }
      return {count,styles};
    })()`);
    assert.ok(rendererCoverage.count > 100);
    assert.deepEqual(rendererCoverage.styles, {outer_grid:4,grid:7,dots:12,empty:0});
    console.log('PASS cspuz renderer coverage: '+rendererCoverage.count+' item/position variants, geometry, unknown items and wrapper contract');
    assert.equal(await evaluate(`(async()=>{
      const {shouldFallback,fallbackReason,mergeFallback,cspuzSolutions}=await import(${JSON.stringify(base + "sdk/solver.js")});
      const kit={status:'ok',engine:'kit',raw:{kind:'akari',solutions:'1',unknown:3,rating_hundredths:250}};
      const cs={status:'ok',engine:'cspuz',solutions:'1',answerKind:'full',raw:{engine:'cspuz',board:{kind:'grid'}}};
      const merged=mergeFallback(kit,cs,'incomplete');
      return ['0','2+'].every(s=>!shouldFallback({status:'ok',raw:{solutions:s}}))&&
        !shouldFallback({status:'ok',raw:{kind:'akari',solutions:'1',unknown:0}})&&
        fallbackReason({status:'ok',raw:{solutions:'?'}})==='undetermined'&&
        fallbackReason({status:'invalid',raw:{}})==='failed'&&fallbackReason({status:'error',raw:{}})==='failed'&&
        fallbackReason({status:'aborted',raw:{}})===null&&
        fallbackReason(kit)==='incomplete'&&fallbackReason({status:'ok',raw:{kind:'slitherlink',solutions:'1',status:'STOPPED'}})==='incomplete'&&
        fallbackReason({status:'ok',raw:{kind:'sudoku',solutions:'1',unsolved:4,solution:[1,2]}})===null&&
        fallbackReason({status:'ok',raw:{kind:'star_battle',solutions:'1',status:'COMPLETED',unknown:0,unsolved:4}})===null&&
        merged.engine==='kit'&&merged.raw.rating_hundredths===250&&merged.raw.fallback.board.kind==='grid'&&
        mergeFallback(kit,{...cs,solutions:'2+'},'incomplete')===kit&&
        mergeFallback(kit,{status:'invalid',raw:{}},'incomplete')===kit&&
        mergeFallback({status:'invalid',raw:{}},cs,'failed').engine==='cspuz-fallback'&&
        mergeFallback({status:'invalid',error:'kit',raw:{}},{status:'invalid',raw:{}},'failed').error==='kit'&&
        cspuzSolutions({isUnique:true,hasAnswer:true})==='1'&&cspuzSolutions({isUnique:false,hasAnswer:true})==='2+'&&
        cspuzSolutions({hasAnswer:false})==='0'&&cspuzSolutions({hasAnswer:true})==='?';
    })()`), true);
    console.log("PASS cspuz multiple examples/common cells, no answer, invalid URL, aliases, all renderer items/styles and fallback predicates");

    const cspuzUrl=cspuzFixtures.unique.hitori;
    for (const url of [cspuzUrl]) {
      const r=await evaluate(`(async()=>{const c=new AbortController();const p=sdk.solve(${JSON.stringify(url)},{signal:c.signal});c.abort();return p})()`);
      assert.equal(r.status,"aborted");
      const replaced=await evaluate(`(async()=>{const first=sdk.solve(${JSON.stringify(url)});const second=sdk.solve(${JSON.stringify(samples.akari)});return [await first,await second]})()`);
      assert.equal(replaced[0].status,"aborted");contract(replaced[1],"akari");
    }
    const cspuzLoadFailure=await evaluate(`(async()=>{
      const create=URL.createObjectURL;
      URL.createObjectURL=()=>create(new Blob([${JSON.stringify(`import ${JSON.stringify(base + "missing-cspuz-worker.js")};`)}],{type:'text/javascript'}));
      try{return await sdk.solve(${JSON.stringify(cspuzUrl)})}finally{URL.createObjectURL=create}
    })()`);
    assert.equal(cspuzLoadFailure.status,"error");
    contract(await evaluate(`sdk.solve(${JSON.stringify(cspuzUrl)})`),"hitori");
    assert.equal(await evaluate("blobs.size"),0);
    console.log("PASS cspuz abort, replacement, worker load failure/recovery and blob cleanup");
    const sk = await evaluate(`sdk.solve(${JSON.stringify(sampleFixtures.shakashaka.hard)})`);
    const lt = await evaluate(`sdk.solve(${JSON.stringify(sampleFixtures.lits.hard)})`);
    const sh = await evaluate(`sdk.solve(${JSON.stringify(sampleFixtures.shikaku.hard)})`);
    const dc = await evaluate(`sdk.solve(${JSON.stringify(sampleFixtures.dbchoco.hard)})`);
    for (const [kind, reason] of [["shikaku", "failed"], ["shikaku", "undetermined"], ["shikaku", "undetermined-stuck"], ["dbchoco", "failed"], ["dbchoco", "undetermined"], ["dbchoco", "undetermined-stuck"], ["lits", "failed"], ["lits", "undetermined"], ["lits", "undetermined-stuck"], ["shakashaka", "failed"], ["shakashaka", "undetermined"], ["shakashaka", "undetermined-stuck"], ["akari", "undetermined"], ["hashi", "undetermined"], ["hashi", "failed"], ["star_battle", "undetermined"], ["star_battle", "failed"], ["nurimisaki", "failed"], ["nurimisaki", "undetermined"], ["nurimisaki", "undetermined-stuck"]]) {
      const url = kind === "shikaku" ? sampleFixtures.shikaku.hard : kind === "dbchoco" ? sampleFixtures.dbchoco.hard : kind === "lits" ? sampleFixtures.lits.hard : kind === "shakashaka" ? sampleFixtures.shakashaka.hard : samples[kind];
      const unknownRaw = kind === "shikaku" ? {
        ...sh.raw, solutions: "?", status: "STOPPED", unknown: reason === "undetermined-stuck" ? 1 : 0,
        ...(reason === "undetermined-stuck" ? {walls: [], rects: [], steps: null, techniques: null, unsolved: 5} : {}),
      } : kind === "dbchoco" ? {
        ...dc.raw, solutions: "?", status: "STOPPED", unknown: reason === "undetermined-stuck" ? 1 : 0,
        ...(reason === "undetermined-stuck" ? { walls: [], steps: null, techniques: null, unsolved: 5 } : {}),
      } : kind === "shakashaka" ? {
        ...sk.raw, solutions: "?", status: "STOPPED", unknown: reason === "undetermined-stuck" ? 1 : 0,
        ...(reason === "undetermined-stuck" ? { cells: [], steps: null, techniques: null, unsolved: 5 } : {}),
      } : ["nurimisaki", "lits"].includes(kind) ? {
        ...(kind === "lits" ? lt.raw : nm.raw), solutions: "?", status: "STOPPED", unknown: reason === "undetermined-stuck" ? 1 : 0,
        ...(reason === "undetermined-stuck" ? { black: [], steps: null, techniques: null, unsolved: 5 } : {}),
      } : { kind, solutions: "?", rating_hundredths: 250, difficulty_version: 1 };
      const fallbackResult=await evaluate(`(async()=>{
        const c=new AbortController();const pending=sdk.solve(${JSON.stringify(url)},{signal:c.signal});c.abort();await pending;
        const NativeWorker=window.Worker;
        let mockCreated=false;
        window.Worker=class extends EventTarget {
          constructor(url,options){super();if(mockCreated)return new NativeWorker(url,options);mockCreated=true}
          postMessage({id}){queueMicrotask(()=>{
            const data=${JSON.stringify(reason)}==='failed' ? {id,ok:false,error:'Could not read URL'} :
              {id,ok:true,json:JSON.stringify(${JSON.stringify(unknownRaw)})};
            this.dispatchEvent(new MessageEvent('message',{data}));this.onmessage?.({data});
          })}
          terminate(){}
        };
        try{return await sdk.solve(${JSON.stringify(url)})}finally{window.Worker=NativeWorker}
      })()`);
      contract(fallbackResult,kind);
      assert.equal(fallbackResult.solutions,"1");
      assert.equal(fallbackResult.answerKind,"full");
      if (kind === "shikaku" && reason !== "failed") {
        assert.equal(fallbackResult.engine, "kit");
        assert.deepEqual(fallbackResult.raw.walls, sh.raw.walls);
        assert.deepEqual(fallbackResult.raw.rects, sh.raw.rects);
        assert.equal(fallbackResult.rating, sh.rating);
        assert.deepEqual(fallbackResult.raw.steps, unknownRaw.steps);
      } else if (kind === "dbchoco" && reason !== "failed") {
        assert.equal(fallbackResult.engine, "kit");
        assert.deepEqual(fallbackResult.raw.walls, dc.raw.walls);
        assert.equal(fallbackResult.rating, dc.rating);
        assert.deepEqual(fallbackResult.raw.steps, unknownRaw.steps);
        assert.equal(fallbackResult.raw.unsolved, unknownRaw.unsolved);
      } else if (kind === "shakashaka" && reason !== "failed") {
        assert.equal(fallbackResult.engine, "kit");
        assert.equal(fallbackResult.rating, sk.rating);
        assert.deepEqual(fallbackResult.raw.cells, sk.raw.cells);
        assert.deepEqual(fallbackResult.raw.steps, unknownRaw.steps);
        assert.equal(fallbackResult.raw.unsolved, unknownRaw.unsolved);
      } else if (kind === "lits" && reason !== "failed") {
        assert.equal(fallbackResult.engine, "kit");
        assert.deepEqual(fallbackResult.raw.black, lt.raw.black);
        assert.equal(fallbackResult.rating, lt.rating);
        assert.deepEqual(fallbackResult.raw.steps, unknownRaw.steps);
      } else if (kind === "nurimisaki" && reason !== "failed") {
        assert.equal(fallbackResult.engine,"kit");
        assert.equal(fallbackResult.rating,nm.rating);
        assert.equal(fallbackResult.difficultyVersion,3);
        assert.deepEqual(fallbackResult.raw.black,nm.raw.black);
        assert.deepEqual(fallbackResult.raw.steps,unknownRaw.steps);
        assert.equal(fallbackResult.raw.unsolved,unknownRaw.unsolved);
      } else {
        assert.equal(fallbackResult.engine,"cspuz-fallback");
        assert.equal(fallbackResult.rating,null);
        if (reason === "undetermined") assert.equal(fallbackResult.raw.rating_hundredths,null);
        assert.equal(fallbackResult.difficultyVersion,null);
      }
      assert.equal(await evaluate(`sdk.renderAnswer(${JSON.stringify(fallbackResult)}) instanceof SVGSVGElement`),true);
      assert.equal(await evaluate("blobs.size"),0);
      // A mocked kit worker must not remain cached for subsequent real solves.
      await evaluate(`(async()=>{const c=new AbortController();const p=sdk.solve(${JSON.stringify(url)},{signal:c.signal});c.abort();await p})()`);
    }
    console.log("PASS kit search-limit and parse failure rechecked by real cspuz worker, full fallback SVG and Nurimisaki rating/steps retained for a unique solution");
    // A board the default limits leave open: the rating arrives first, then the longer run adds the
    // steps. The kit worker is mocked (no own puzzle is that hard); cspuz confirms the answer for real.
    const stuckRaw = { ...nm.raw, solutions: "?", status: "STOPPED", unknown: 1, black: [], steps: null,
      techniques: null, unsolved: 5, steps_pending: true };
    const stepsRaw = { kind: "nurimisaki", solved: true, black: nm.raw.black, top_technique: nm.raw.top_technique,
      tier: nm.raw.tier, step_count: nm.raw.step_count, techniques: nm.raw.techniques, steps: nm.raw.steps };
    for (const [ask, found] of [[true, true], [true, false], [false, true]]) {
      const run = await evaluate(`(async()=>{
        const c=new AbortController();const pending=sdk.solve(${JSON.stringify(samples.nurimisaki)},{signal:c.signal});c.abort();await pending;
        const NativeWorker=window.Worker;
        let mockCreated=false;const asked=[];
        window.Worker=class extends EventTarget {
          constructor(url,options){super();if(mockCreated)return new NativeWorker(url,options);mockCreated=true}
          postMessage({id,steps}){asked.push(steps===true);queueMicrotask(()=>{
            const raw=steps ? ${JSON.stringify(found ? stepsRaw : { kind: "nurimisaki", solved: false, black: [] })} : ${JSON.stringify(stuckRaw)};
            const data={id,ok:true,json:JSON.stringify(raw)};
            this.dispatchEvent(new MessageEvent('message',{data}));this.onmessage?.({data});
          })}
          terminate(){}
        };
        const parts=[];
        try{const final=await sdk.solve(${JSON.stringify(samples.nurimisaki)},{steps:${ask},onPartial:r=>parts.push(r)});return {final,parts,asked}}
        finally{window.Worker=NativeWorker}
      })()`);
      contract(run.final, "nurimisaki");
      assert.equal(run.final.solutions, "1"); assert.equal(run.final.rating, nm.rating);
      assert.equal(run.final.stepsPending, false); assert.deepEqual(run.final.raw.black, nm.raw.black);
      assert.deepEqual(run.asked, ask ? [false, true] : [false]);
      if (ask) {
        assert.equal(run.parts.length, 1);
        assert.equal(run.parts[0].stepsPending, true); assert.equal(run.parts[0].rating, nm.rating);
        assert.equal(run.parts[0].raw.steps, null);
      } else assert.equal(run.parts.length, 0);
      if (ask && found) {
        assert.deepEqual(run.final.raw.steps, nm.raw.steps); assert.equal(run.final.raw.unsolved, 0);
        assert.equal(run.final.raw.steps_failed, undefined);
      } else {
        assert.equal(run.final.raw.steps, null); assert.equal(run.final.raw.unsolved, 5);
        assert.equal(run.final.raw.steps_failed, ask ? true : undefined);
      }
      await evaluate(`(async()=>{const c=new AbortController();const p=sdk.solve(${JSON.stringify(samples.nurimisaki)},{signal:c.signal});c.abort();await p})()`);
    }
    console.log("PASS Nurimisaki steps stage: rating first, steps from the longer run, off unless asked, failure kept apart");
    // A board the default limits leave open, solved with { unlimited: true }: the kit goes on without limits
    // and cspuz runs beside it. The kit worker is mocked so each order of arrival can be played; cspuz is real.
    const openRun = (url, firstRaw, moreRaw, when, options) => evaluate(`(async()=>{
      const c=new AbortController();const pending=sdk.solve(${JSON.stringify(url)},{signal:c.signal});c.abort();await pending;
      const NativeWorker=window.Worker;
      let mockCreated=false,sendMore=null,stopped=0;const asked=[];
      window.Worker=class extends EventTarget {
        constructor(url,options){super();if(mockCreated)return new NativeWorker(url,options);mockCreated=true}
        postMessage({id,more}){
          asked.push(more===true);
          const send=raw=>{const data={id,ok:true,json:JSON.stringify(raw)};this.dispatchEvent(new MessageEvent('message',{data}));this.onmessage?.({data})};
          if(!more)queueMicrotask(()=>send(${JSON.stringify(firstRaw)}));
          else if(${JSON.stringify(when)}==='first')queueMicrotask(()=>send(${JSON.stringify(moreRaw)}));
          else if(${JSON.stringify(when)}==='last')sendMore=()=>send(${JSON.stringify(moreRaw)});
        }
        terminate(){stopped++}
      };
      const parts=[];const stop=new AbortController();
      try{
        // "last": the kit answers only once cspuz has shown the answer. "abort": the caller stops there instead.
        const final=await sdk.solve(${JSON.stringify(url)},{...${JSON.stringify(options)},signal:stop.signal,onPartial:r=>{
          parts.push(r);if(${JSON.stringify(when)}==='abort')stop.abort();else sendMore?.()}});
        return {final,parts,asked,stopped};
      }finally{window.Worker=NativeWorker}
    })()`);
    for (const [kind, real, answer] of [["lits", lt, "black"], ["shakashaka", sk, "cells"], ["dbchoco", dc, "walls"], ["shikaku", sh, "walls"]]) {
      const url = sampleFixtures[kind].hard;
      const open = { ...real.raw, solutions: "?", status: "STOPPED", unknown: 1, [answer]: [], steps: null,
        techniques: null, unsolved: 5, more_pending: true, ...(kind === "shikaku" ? {rects: []} : {}) };
      const solved = { ...real.raw, more_pending: false };
      for (const [ask, when, found] of [[true, "first", true], [true, "last", true], [true, "first", false], [true, "last", false], [false, "first", true]]) {
        const run = await openRun(url, open, found ? solved : { ...open, more_pending: false }, when, { unlimited: ask });
        contract(run.final, kind);
        assert.equal(run.final.engine, "kit"); assert.equal(run.final.solutions, "1"); assert.equal(run.final.answerKind, "full");
        assert.equal(run.final.raw.more_pending, false); assert.equal(run.final.ratingPending, false);
        assert.deepEqual(run.final.raw[answer], real.raw[answer]); assert.equal(run.final.rating, real.rating);
        assert.deepEqual(run.asked, ask ? [false, true] : [false]);
        if (ask && when === "last") {
          // cspuz came first: the answer is shown while the kit is still measuring.
          assert.equal(run.parts.length, 1);
          assert.equal(run.parts[0].ratingPending, true); assert.equal(run.parts[0].solutions, "1");
          assert.equal(run.parts[0].answerKind, "full"); assert.equal(run.parts[0].rating, null);
          assert.equal(run.parts[0].raw.steps, null); assert.deepEqual(run.parts[0].raw[answer], real.raw[answer]);
        } else assert.equal(run.parts.length, 0);
        if (ask && found) { assert.deepEqual(run.final.raw.steps, real.raw.steps); assert.equal(run.final.raw.unsolved, 0); }
        else { assert.equal(run.final.raw.steps, null); assert.equal(run.final.raw.unsolved, 5); }
        // The kit finished first: cspuz is no longer needed and is stopped.
        assert.equal(await evaluate("blobs.size"), 0);
      }
      // Several answers: cspuz settles it, and the kit, which could never finish, is stopped.
      const many = await openRun(sampleFixtures[kind].multiple, open, null, "never", { unlimited: true });
      assert.equal(many.final.status, "ok"); assert.equal(many.final.solutions, "2+");
      assert.equal(many.final.engine, "cspuz-fallback"); assert.equal(many.final.rating, null);
      assert.equal(many.parts.length, 0); assert.equal(many.stopped, 1);
      // Stopping while the kit is still at work leaves nothing running.
      const halted = await openRun(url, open, null, "abort", { unlimited: true });
      assert.equal(halted.final.status, "aborted"); assert.equal(halted.parts.length, 1); assert.equal(halted.stopped, 1);
      assert.equal(await evaluate("blobs.size"), 0);
      await evaluate(`(async()=>{const c=new AbortController();const p=sdk.solve(${JSON.stringify(url)},{signal:c.signal});c.abort();await p})()`);
    }
    console.log("PASS open boards with unlimited: kit first, cspuz first, kit stuck, several answers, abort, off unless asked");
    // Both workers mocked, to play the answers cspuz does not give for the fixtures: no verdict, a broken
    // board, a failure, and a count that differs from the kit's. Each reply comes after its own delay.
    const bothRun = (url, firstRaw, kitMore, cspuz, options = { unlimited: true }) => evaluate(`(async()=>{
      const drop=async()=>{for(const u of [${JSON.stringify(url)},${JSON.stringify(cspuzUrl)}]){
        const c=new AbortController();const p=sdk.solve(u,{signal:c.signal});c.abort();await p}};
      await drop();
      const NativeWorker=window.Worker;
      let made=0;const stopped=[0,0];
      window.Worker=class extends EventTarget {
        constructor(){super();this.n=made++}
        postMessage(message){
          const send=(body,delay)=>setTimeout(()=>{if(this.dead)return;const data={id:message.id,...body};
            this.dispatchEvent(new MessageEvent('message',{data}));this.onmessage?.({data})},delay);
          const kitMore=${JSON.stringify(kitMore)},cspuz=${JSON.stringify(cspuz)};
          if(this.n>0)send(cspuz.body,cspuz.delay);
          else if(!message.more)send({ok:true,json:JSON.stringify(${JSON.stringify(firstRaw)})},0);
          else if(kitMore)send(kitMore.body,kitMore.delay);
        }
        terminate(){this.dead=true;stopped[this.n]++}
      };
      const parts=[];
      try{const final=await sdk.solve(${JSON.stringify(url)},{...${JSON.stringify(options)},onPartial:r=>parts.push(r)});return {final,parts,stopped:[...stopped],made}}
      finally{window.Worker=NativeWorker;await drop()}
    })()`);
    const kitReply = (raw, delay) => ({ delay, body: { ok: true, json: JSON.stringify(raw) } });
    const cspuzReply = (board, delay) => ({ delay, body: { ok: true, solve: { status: "ok", description: { width: 5, height: 5, data: [], ...board } } } });
    {
      const url = sampleFixtures.lits.hard;
      const open = { ...lt.raw, solutions: "?", status: "STOPPED", unknown: 1, black: [], steps: null,
        techniques: null, unsolved: 5, more_pending: true };
      const solved = { ...lt.raw, more_pending: false };
      // cspuz finds an answer and cannot say whether it is the only one: the kit goes on and settles it.
      let run = await bothRun(url, open, kitReply(solved, 300), cspuzReply({ hasAnswer: true }, 0));
      assert.equal(run.final.solutions, "1"); assert.equal(run.final.engine, "kit");
      assert.deepEqual(run.final.raw.steps, lt.raw.steps); assert.deepEqual(run.stopped, [0, 0]); assert.equal(run.parts.length, 0);
      run = await bothRun(url, open, kitReply({ ...open, more_pending: false }, 300), cspuzReply({ hasAnswer: true }, 0));
      assert.equal(run.final.status, "ok"); assert.equal(run.final.solutions, "?"); assert.deepEqual(run.stopped, [0, 0]);
      // No answer at all: the kit stops.
      run = await bothRun(url, open, null, cspuzReply({ hasAnswer: false }, 0));
      assert.equal(run.final.solutions, "0"); assert.deepEqual(run.stopped, [1, 0]);
      // cspuz fails: the kit's own run still counts.
      run = await bothRun(url, open, kitReply(solved, 300), { delay: 0, body: { ok: false, error: "x", errorKey: "solver_failed" } });
      assert.equal(run.final.solutions, "1"); assert.equal(run.final.engine, "kit"); assert.deepEqual(run.final.raw.steps, lt.raw.steps);
      // The kit's run breaks down (a Wasm trap): its worker is thrown away and cspuz decides.
      run = await bothRun(url, open, { delay: 0, body: { ok: false, error: "unreachable", errorKey: "solver_failed" } },
        cspuzReply({ hasAnswer: true, isUnique: false }, 300));
      assert.equal(run.final.status, "ok"); assert.equal(run.final.solutions, "2+"); assert.deepEqual(run.stopped, [1, 0]);
      // A unique verdict without a board cannot be merged. That is cspuz failing: the kit's finished board
      // stands, and the solve fails only if the kit stops short. Neither order leaves a worker at work.
      const boardless = { hasAnswer: true, isUnique: true, data: undefined };
      for (const [kitDelay, cspuzDelay] of [[300, 0], [0, 300]]) {
        run = await bothRun(url, open, kitReply(solved, kitDelay), cspuzReply(boardless, cspuzDelay));
        assert.equal(run.final.solutions, "1"); assert.equal(run.final.engine, "kit");
        assert.deepEqual(run.final.raw.steps, lt.raw.steps); assert.equal(run.parts.length, 0);
        assert.deepEqual(run.stopped, kitDelay ? [0, 0] : [0, 1]);
        run = await bothRun(url, open, kitReply({ ...open, more_pending: false }, kitDelay), cspuzReply(boardless, cspuzDelay));
        assert.equal(run.final.status, "error"); assert.deepEqual(run.stopped, [0, 0]); assert.equal(run.parts.length, 0);
      }
      assert.equal(run.made, 2);
    }
    {
      // Shakashaka where the board without triangles fits every other rule: cspuz counts it and the kit,
      // like pzpr, does not. Whichever comes first, the kit's finished board stands.
      const url = sampleFixtures.shakashaka.hard;
      const open = { ...sk.raw, solutions: "?", status: "STOPPED", unknown: 1, cells: [], steps: null,
        techniques: null, unsolved: 5, more_pending: true, blank_fits: true };
      const solved = { ...sk.raw, more_pending: false, blank_fits: true };
      const several = { hasAnswer: true, isUnique: false, width: sk.raw.cols, height: sk.raw.rows };
      for (const [kitDelay, cspuzDelay] of [[300, 0], [0, 300]]) {
        const run = await bothRun(url, open, kitReply(solved, kitDelay), cspuzReply(several, cspuzDelay));
        assert.equal(run.final.solutions, "1"); assert.equal(run.final.engine, "kit");
        assert.deepEqual(run.final.raw.steps, sk.raw.steps); assert.equal(run.parts.length, 0);
      }
      // The kit stops short: only then does cspuz's verdict stand, as before.
      let run = await bothRun(url, open, kitReply({ ...open, more_pending: false }, 300), cspuzReply(several, 0));
      assert.equal(run.final.solutions, "2+"); assert.deepEqual(run.stopped, [0, 0]);
      // Where the two agree on the rules, cspuz's "several" ends the kit's run at once.
      run = await bothRun(url, { ...open, blank_fits: false }, kitReply(solved, 300), cspuzReply(several, 0));
      assert.equal(run.final.solutions, "2+"); assert.deepEqual(run.stopped, [1, 0]);
    }
    assert.equal(await evaluate("blobs.size"), 0);
    console.log("PASS open boards with unlimited: no verdict, no answer, failures on either side, a board that cannot be merged, differing rules");
    // Two columns, where an S piece runs over a row end: the count stops at its limit, no technique may
    // finish the board, and cspuz finds the second answer.
    const narrow = "p?lits/2/150/mb5ipcmb5ipcmb5ipcmb5ipcmb5ipc1hoce33gos671hoce33gos671hoce33gos671hoce33gos671hoce33gos64";
    for (const unlimited of [false, true]) {
      const result = await evaluate(`sdk.solve(${JSON.stringify(narrow)},{unlimited:${unlimited}})`);
      assert.equal(result.status, "ok"); assert.equal(result.solutions, "2+"); assert.equal(result.rating, null);
    }
    console.log("PASS LITS on two columns: several answers are not taken for one");
    // The same with nothing mocked: the count knows the answer, and only the run without limits gives the steps.
    const tiled = tiledShakashaka();
    const tiledPlain = await evaluate(`sdk.solve(${JSON.stringify(tiled)}).then(r=>({...r,raw:{...r.raw,cells:r.raw.cells.length}}))`);
    assert.equal(tiledPlain.status, "ok"); assert.equal(tiledPlain.solutions, "1"); assert.equal(tiledPlain.answerKind, "full");
    assert.equal(tiledPlain.raw.steps, null); assert.equal(tiledPlain.raw.more_pending, false); assert.equal(tiledPlain.raw.cells, 109 * 109);
    const tiledMore = await evaluate(`(async()=>{const parts=[];const r=await sdk.solve(${JSON.stringify(tiled)},{unlimited:true,onPartial:p=>parts.push(p.ratingPending)});
      return {...r,parts,raw:{...r.raw,cells:r.raw.cells.length,steps:r.raw.steps?.length,techniques:null}}})()`);
    assert.equal(tiledMore.status, "ok"); assert.equal(tiledMore.solutions, "1"); assert.equal(tiledMore.engine, "kit");
    assert.ok(tiledMore.raw.steps > 1000); assert.equal(tiledMore.raw.unsolved, 0); assert.ok(tiledMore.stars >= 1);
    assert.deepEqual(tiledMore.parts, [true]); assert.equal(tiledMore.raw.more_pending, false);
    console.log("PASS Shakashaka board left open by the default limits: steps only with unlimited");
    for (const [kind,url] of Object.entries(cspuzFixtures.kitIncomplete)) {
      const r=await evaluate(`sdk.solve(${JSON.stringify(url)})`);
      contract(r,kind);
      assert.equal(r.engine,"kit");assert.equal(r.solutions,"1");assert.ok(r.rating>0);
      assert.equal(r.raw.status,"STOPPED");assert.equal(r.raw.fallback.engine,"cspuz");assert.equal(r.answerKind,"full");
      assert.equal(await evaluate(`sdk.renderAnswer(${JSON.stringify(r)}) instanceof SVGSVGElement`),true);
    }
    console.log("PASS kit techniques stopped: rating kept and answer board completed by cspuz");

    await evaluate("document.querySelector('#form').requestSubmit()");
    await until("document.querySelector('#result').textContent.includes('elapsedMs')");
    contract(await evaluate("JSON.parse(document.querySelector('#result').textContent)"), "numlin");
    assert.ok(await evaluate("document.querySelector('#board svg') instanceof SVGSVGElement"));
    await send("Page.navigate", { url: base + "?lang=ja&engine=dfs&threads=4&url=" + encodeURIComponent(samples.sudoku) });
    await until("document.readyState==='complete' && document.querySelector('#form')?.elements.engine.value==='dfs'");
    await evaluate("import('./main.js')");
    assert.equal(await evaluate("document.querySelector('#url').value"), samples.sudoku);
    assert.equal(await evaluate("document.querySelector('#form').elements.threads.value"), "4");
    await evaluate("document.querySelector('#form').requestSubmit()");
    await mainBoardReady();
    assert.ok(await evaluate("!!document.querySelector('#board svg') && !!document.querySelector('#verdict .rating-bar') && document.querySelector('#error').hidden"));
    assert.ok(await evaluate("testWorkers.every(w=>!w.testUrl.startsWith('blob:'))"));
    for (const [kind, url] of Object.entries(samples)) {
      await evaluate(`document.querySelector('#url').value=${JSON.stringify(url)};document.querySelector('#form').requestSubmit()`);
      await mainBoardReady();
      const snapshot = await evaluate("boardSnapshot(document.querySelector('#board svg'))");
      const expected = structuredClone(boardBaseline[kind]);
      // Numberlink now carries its white background inside the SVG for external hosts.
      if (kind === "numlin") { expected.elements++; expected.tags.rect++; }
      assert.deepEqual(snapshot, expected, `Main board changed: ${kind}`);
      assert.deepEqual(snapshot, sdkBoards[kind], `Main/SDK board mismatch: ${kind}`);
      assert.deepEqual(await evaluate("boardAppearance(document.querySelector('#board svg'))"), sdkAppearance[kind], `Main/SDK appearance mismatch: ${kind}`);
      assert.ok(await evaluate("document.querySelector('#error').hidden"));
      assert.equal(await evaluate("document.querySelector('#hw-steps').hidden"), !["yajilin", "heyawake", "hashi", "star_battle", "nurimisaki"].includes(kind));
    }
    console.log("PASS main page: all 11 boards match fixture element counts/viewBox/width and CSS-free SDK appearance");
    await evaluate(`window.releaseFinal=null;window.holdFinal=true;document.querySelector('#url').value=${JSON.stringify(samples.hashi)};document.querySelector('#form').requestSubmit()`);
    await until("typeof window.releaseFinal==='function' && !document.querySelector('#output').hidden");
    assert.equal(await evaluate("document.querySelector('#verdict .label').textContent"), "唯一解");
    assert.equal(await evaluate("document.querySelector('#verdict .sub').textContent"), "難易度を測定中…");
    assert.deepEqual(await evaluate("boardSnapshot(document.querySelector('#board svg'))"), sdkBoards.hashi);
    assert.ok(await evaluate("document.querySelector('#hw-steps').hidden"));
    await evaluate("releaseFinal()"); await mainBoardReady();
    assert.match(await evaluate("document.querySelector('#verdict .label').textContent"), /^★[1-5]\(\d\.\d\d\)$/);
    assert.ok(await evaluate("!!document.querySelector('#verdict .rating-bar') && !document.querySelector('#hw-steps').hidden && !document.querySelector('#hw-steps').open"));
    assert.match(await evaluate("document.querySelector('#detail').textContent"), /hashi-kit/);
    assert.ok((await evaluate("document.querySelector('#verdict .sub').textContent")).includes(hashi.raw.top_technique.label));
    await evaluate("document.querySelector('[name=language][value=en]').click()");
    const englishTechnique = await evaluate("document.querySelector('#verdict .sub').textContent");
    assert.match(englishTechnique, /^Hardest technique: [A-Za-z0-9]/);
    assert.ok(!englishTechnique.includes(hashi.raw.top_technique.label));
    assert.match(await evaluate("document.querySelector('#detail').textContent"), /Rating steps/);
    await evaluate("document.querySelector('[name=language][value=ja]').click()");
    await evaluate("document.querySelector('#hw-steps summary').click()");
    await until("document.querySelector('.hw-step-board')");
    const hashiState = () => evaluate(`({
      at:document.querySelector('#hw-step-range').valueAsNumber,
      heading:document.querySelector('#hw-step-heading').textContent,
      lines:document.querySelectorAll('#board line').length,
      current:document.querySelectorAll('#board line.hw-step-current').length,
      recent:document.querySelectorAll('#board line.hw-step-recent').length
    })`);
    const checkHashiAt = async at => {
      const state = await hashiState();
      assert.equal(state.at, at);
      assert.ok(state.heading.startsWith(`${at} / ${hashi.raw.steps.length} 手め`));
      assert.equal(state.lines, hashi.raw.steps.slice(0, at).reduce((n,s)=>n+s.bridges.reduce((a,b)=>a+b[4],0),0));
      assert.equal(state.current, at ? hashi.raw.steps[at-1].bridges.reduce((n,b)=>n+b[4],0) : 0);
      return state;
    };
    await checkHashiAt(0);
    await evaluate("document.querySelector('#hw-step-next').click()");
    const groupedAt = hashi.raw.steps.findIndex(s => !s.basic) + 1 || hashi.raw.steps.length;
    assert.equal((await checkHashiAt(groupedAt)).recent, hashi.raw.steps.slice(0, groupedAt - 1).reduce((n,s)=>n+s.bridges.reduce((a,b)=>a+b[4],0),0));
    await evaluate("document.querySelector('#hw-step-first').click();document.querySelector('#hw-step-group').click();document.querySelector('#hw-step-next').click()");
    await checkHashiAt(1);
    await evaluate("document.querySelector('#hw-step-last').click()");
    await checkHashiAt(hashi.raw.steps.length);
    await evaluate("document.querySelector('#hw-step-first').click()");
    await checkHashiAt(0);
    await evaluate("document.querySelector('#hw-step-types button:first-child').click()");
    const chipAt = (await hashiState()).at;
    assert.ok(chipAt > 0);
    const chipLabel = hashi.raw.steps[chipAt - 1].label;
    const positions = hashi.raw.steps.flatMap((s,i) => s.label === chipLabel ? [i+1] : []);
    await evaluate("document.querySelector('#hw-step-types button:first-child').click()");
    await checkHashiAt(positions[1] ?? positions[0]);
    await send("Emulation.setDeviceMetricsOverride", {width:390,height:844,deviceScaleFactor:1,mobile:true});
    await until("innerWidth===390");
    assert.ok(await evaluate(`(()=>{
      const selectors=['#board svg','#hw-step-range','.hw-step-buttons','#hw-step-types','#hw-steps'];
      return selectors.every(s=>{const el=document.querySelector(s),r=el.getBoundingClientRect();return r.left>=0&&r.right<=390&&el.scrollWidth<=el.clientWidth+1;});
    })()`));
    await send("Emulation.clearDeviceMetricsOverride");
    console.log("PASS main page Hashiwokakero: answer first, rating, bilingual technique, steps and 390px layout");
    await evaluate(`window.releaseFinal=null;window.holdFinal=true;document.querySelector('#url').value=${JSON.stringify(samples.star_battle)};document.querySelector('#form').requestSubmit()`);
    await until("typeof window.releaseFinal==='function' && !document.querySelector('#output').hidden");
    assert.equal(await evaluate("document.querySelector('#verdict .sub').textContent"), "難易度を測定中…");
    assert.deepEqual(await evaluate("boardSnapshot(document.querySelector('#board svg'))"), sdkBoards.star_battle);
    assert.ok(await evaluate("document.querySelector('#hw-steps').hidden"));
    await evaluate("releaseFinal()"); await mainBoardReady();
    assert.match(await evaluate("document.querySelector('#verdict .label').textContent"), /^★[1-5]\(\d\.\d\d\)$/);
    assert.match(await evaluate("document.querySelector('#detail').textContent"), /starbattle-kit/);
    assert.ok(await evaluate("!document.querySelector('#hw-steps').hidden && !document.querySelector('#hw-steps').open"));
    await evaluate("document.querySelector('#hw-steps summary').click()");
    await until("document.querySelector('.hw-step-board')");
    const sbState = () => evaluate(`({
      at:document.querySelector('#hw-step-range').valueAsNumber,
      heading:document.querySelector('#hw-step-heading').textContent,
      stars:document.querySelectorAll('#board polygon').length,
      crosses:document.querySelectorAll('#board path').length,
      recent:document.querySelectorAll('#board .hw-step-recent').length,
      current:document.querySelectorAll('#board polygon.hw-step-current,#board path.hw-step-current').length
    })`);
    const checkSBAt = async at => {
      const state = await sbState();
      assert.equal(state.at,at);
      assert.ok(state.heading.startsWith(`${at} / 全 ${sb.raw.steps.length} 手目`));
      assert.equal(state.stars,sb.raw.steps.slice(0,at).reduce((n,s)=>n+s.stars.length,0));
      assert.equal(state.current,at ? sb.raw.steps[at-1].stars.length+sb.raw.steps[at-1].crosses.length : 0);
      return state;
    };
    await checkSBAt(0);
    assert.match((await sbState()).heading,/問題/);
    await evaluate("document.querySelector('#hw-step-next').click()");
    const sbGroupedAt = sb.raw.steps.findIndex(s=>!s.basic)+1 || sb.raw.steps.length;
    assert.equal((await checkSBAt(sbGroupedAt)).recent,sb.raw.steps.slice(0,sbGroupedAt-1).reduce((n,s)=>n+s.stars.length+s.crosses.length,0));
    await evaluate("document.querySelector('#hw-step-first').click();document.querySelector('#hw-step-group').click();document.querySelector('#hw-step-next').click()");
    await checkSBAt(1);
    await evaluate("document.querySelector('#hw-step-last').click()");
    assert.equal((await checkSBAt(sb.raw.steps.length)).crosses,sb.raw.rows*sb.raw.cols-sb.raw.stars.length);
    await evaluate("document.querySelector('#hw-step-first').click()");
    await checkSBAt(0);
    await evaluate("document.querySelector('#hw-step-types button:first-child').click()");
    const sbChipAt=(await sbState()).at;
    const sbChipId=sb.raw.steps[sbChipAt-1].technique;
    const sbPositions=sb.raw.steps.flatMap((s,i)=>s.technique===sbChipId?[i+1]:[]);
    assert.equal(sbChipAt,sbPositions[0]);
    await evaluate("document.querySelector('#hw-step-types button:first-child').click()");
    await checkSBAt(sbPositions[1]??sbPositions[0]);
    const jaSBHeading=(await sbState()).heading;
    await evaluate("document.querySelector('[name=language][value=en]').click()");
    assert.notEqual((await sbState()).heading,jaSBHeading);
    assert.match((await sbState()).heading,/^Step \d+ \/ \d+　[A-Za-z]/);
    await send("Emulation.setDeviceMetricsOverride",{width:390,height:844,deviceScaleFactor:1,mobile:true});
    await until("innerWidth===390");
    assert.ok(await evaluate(`(()=>{
      const selectors=['#board svg','#hw-step-range','.hw-step-buttons','#hw-step-types','#hw-steps'];
      return selectors.every(s=>{const el=document.querySelector(s),r=el.getBoundingClientRect();return r.left>=0&&r.right<=390&&el.scrollWidth<=el.clientWidth+1;});
    })()`));
    assert.ok(await evaluate(`(async()=>{
      const {boardSVG}=await import('./board.js');
      const raw={kind:'star_battle',cols:20,rows:20,rooms:Array.from({length:400},(_,i)=>Math.floor(i/20)),stars:[],solutions:'2+'};
      const board=document.querySelector('#board'), old=board.firstElementChild, svg=boardSVG(raw);
      board.replaceChildren(svg);
      const rect=svg.getBoundingClientRect(), fits=rect.left>=0&&rect.right<=390&&board.scrollWidth<=board.clientWidth+1;
      board.replaceChildren(old);return fits;
    })()`));
    await send("Emulation.clearDeviceMetricsOverride");
    await evaluate("document.querySelector('[name=language][value=ja]').click()");
    console.log("PASS main page Star Battle: answer first, rating, navigation, grouping, technique buttons, bilingual steps and 390px/20x20 layout");
    await evaluate(`window.releaseFinal=null;window.holdFinal=true;document.querySelector('#url').value=${JSON.stringify(samples.nurimisaki)};document.querySelector('#form').requestSubmit()`);
    await until("typeof window.releaseFinal==='function' && !document.querySelector('#output').hidden");
    assert.equal(await evaluate("document.querySelector('#verdict .sub').textContent"), "難易度を測定中…");
    assert.ok(await evaluate("document.querySelector('#hw-steps').hidden"));
    await evaluate("releaseFinal()"); await mainBoardReady();
    assert.match(await evaluate("document.querySelector('#verdict .label').textContent"), /^★[1-5]\(\d\.\d\d\)$/);
    assert.match(await evaluate("document.querySelector('#detail').textContent"), /nurimisaki-kit/);
    assert.ok(await evaluate("!document.querySelector('#hw-steps').hidden && !document.querySelector('#hw-steps').open"));
    await evaluate("document.querySelector('#hw-steps summary').click()");
    await until("document.querySelector('.hw-step-board')");
    const nmState = () => evaluate(`({
      at:document.querySelector('#hw-step-range').valueAsNumber,
      heading:document.querySelector('#hw-step-heading').textContent,
      black:document.querySelectorAll('#board .hw-step-black').length,
      white:document.querySelectorAll('#board .hw-step-white').length,
      recent:document.querySelectorAll('#board .hw-step-recent').length,
      current:document.querySelectorAll('#board .hw-step-black.hw-step-current,#board .hw-step-white.hw-step-current').length
    })`);
    const checkNMAt = async at => {
      const state = await nmState();
      assert.equal(state.at,at);
      assert.ok(state.heading.startsWith(`${at} / 全 ${nm.raw.steps.length} 手目`));
      assert.equal(state.black,nm.raw.steps.slice(0,at).reduce((n,s)=>n+s.black.length,0));
      assert.equal(state.white,nm.raw.steps.slice(0,at).reduce((n,s)=>n+s.white.length,0));
      assert.equal(state.current,at ? nm.raw.steps[at-1].black.length+nm.raw.steps[at-1].white.length : 0);
      return state;
    };
    await checkNMAt(0);
    assert.match((await nmState()).heading,/問題/);
    // Restore grouped navigation if the previous puzzle turned it off.
    await evaluate("if(!document.querySelector('#hw-step-group').checked)document.querySelector('#hw-step-group').click();document.querySelector('#hw-step-next').click()");
    const nmGroupedAt = nm.raw.steps.findIndex(s=>!s.basic)+1 || nm.raw.steps.length;
    assert.equal((await checkNMAt(nmGroupedAt)).recent,nm.raw.steps.slice(0,nmGroupedAt-1).reduce((n,s)=>n+s.black.length+s.white.length,0));
    await evaluate("document.querySelector('#hw-step-first').click();document.querySelector('#hw-step-group').click();document.querySelector('#hw-step-next').click()");
    await checkNMAt(1);
    await evaluate("document.querySelector('#hw-step-last').click()");
    await checkNMAt(nm.raw.steps.length);
    await evaluate("document.querySelector('#hw-step-first').click()");
    await checkNMAt(0);
    await evaluate("document.querySelector('#hw-step-types button:first-child').click()");
    const nmChipAt=(await nmState()).at;
    const nmChipId=nm.raw.steps[nmChipAt-1].technique;
    const nmPositions=nm.raw.steps.flatMap((s,i)=>s.technique===nmChipId?[i+1]:[]);
    assert.equal(nmChipAt,nmPositions[0]);
    await evaluate("document.querySelector('#hw-step-types button:first-child').click()");
    await checkNMAt(nmPositions[1]??nmPositions[0]);
    await evaluate("document.querySelector('[name=language][value=en]').click()");
    assert.ok((await nmState()).heading.endsWith(nm.raw.techniques.find(t=>t.id===nmChipId).name_en));
    await evaluate(`document.querySelector('#url').value=${JSON.stringify(sampleFixtures.shakashaka.hard)};document.querySelector('#form').requestSubmit()`);
    await mainBoardReady();
    assert.ok(await evaluate("!document.querySelector('#hw-steps').hidden"));
    await evaluate("document.querySelector('#hw-steps summary').click()");
    await until("document.querySelector('.hw-step-board')");
    await evaluate("document.querySelector('#hw-step-last').click()");
    assert.ok(await evaluate("document.querySelectorAll('#board .hw-step-triangle').length>0"));
    assert.match(await evaluate("document.querySelector('#detail').textContent"), /shakashaka-kit/);
    assert.match(await evaluate("document.querySelector('#detail').textContent"), /Black cells/);
    assert.match(await evaluate("document.querySelector('#hw-step-description').textContent"), /Fixes|Marks/);
    await send("Emulation.setDeviceMetricsOverride",{width:390,height:844,deviceScaleFactor:1,mobile:true});
    await until("innerWidth===390");
    assert.ok(await evaluate(`['#board svg','#hw-step-range','.hw-step-buttons','#hw-step-types','#hw-steps'].every(s=>{const e=document.querySelector(s),r=e.getBoundingClientRect();return r.left>=0&&r.right<=390&&e.scrollWidth<=e.clientWidth+1})`));
    await send("Emulation.clearDeviceMetricsOverride");
    console.log("PASS main page Shakashaka: steps, English and 390px layout");
    // The page asks for a run without limits: a board the default limits leave open still gets its steps.
    await evaluate(`document.querySelector('#url').value=${JSON.stringify(tiledShakashaka())};document.querySelector('#form').requestSubmit()`);
    await mainBoardReady();
    await until("!document.querySelector('#hw-steps').hidden&&document.querySelector('#solving').hidden");
    assert.ok(await evaluate("Number(document.querySelector('#hw-step-range').max)>0"));
    console.log("PASS main page Shakashaka: a board left open by the default limits is solved without limits");
    await evaluate(`document.querySelector('#url').value=${JSON.stringify(sampleFixtures.lits.hard)};document.querySelector('#form').requestSubmit()`);
    await mainBoardReady();
    assert.ok(await evaluate("!document.querySelector('#hw-steps').hidden"));
    await evaluate("document.querySelector('#hw-steps summary').click()");
    await until("document.querySelector('.hw-step-board')");
    await evaluate("document.querySelector('#hw-step-last').click()");
    assert.match(await evaluate("document.querySelector('#detail').textContent"), /lits-kit/);
    assert.match(await evaluate("document.querySelector('#hw-step-description').textContent"), /Fixes/);
    await send("Emulation.setDeviceMetricsOverride",{width:390,height:844,deviceScaleFactor:1,mobile:true});
    await until("innerWidth===390");
    assert.ok(await evaluate(`['#board svg','#hw-step-range','.hw-step-buttons','#hw-step-types','#hw-steps'].every(s=>{const e=document.querySelector(s),r=e.getBoundingClientRect();return r.left>=0&&r.right<=390&&e.scrollWidth<=e.clientWidth+1})`));
    await send("Emulation.clearDeviceMetricsOverride");
    console.log("PASS main page LITS: steps, English and 390px layout");
    const shMobile = await evaluate(`(async()=> (await (await import('./sdk/v1/index.js')).solve(${JSON.stringify(sampleFixtures.shikaku.mobile)})).raw)()`);
    await evaluate(`document.querySelector('#url').value=${JSON.stringify(sampleFixtures.shikaku.mobile)};document.querySelector('#form').requestSubmit()`);
    await mainBoardReady();
    assert.ok(await evaluate("!document.querySelector('#hw-steps').hidden"));
    await evaluate("document.querySelector('#hw-steps summary').click()");
    await until("document.querySelector('.hw-step-board')");
    await evaluate("document.querySelector('#hw-step-last').click()");
    assert.match(await evaluate("document.querySelector('#detail').textContent"), /shikaku-kit/);
    assert.match(await evaluate("document.querySelector('#hw-step-description').textContent"), /Fixes/);
    assert.equal(await evaluate("document.querySelectorAll('#board .hw-step-wall').length"), shMobile.walls.length);
    await evaluate("document.querySelector('[name=language][value=ja]').click()");
    assert.match(await evaluate("document.querySelector('#hw-step-description').textContent"), /マスが決まる/);
    await evaluate("document.querySelector('[name=language][value=en]').click()");
    await send("Emulation.setDeviceMetricsOverride",{width:390,height:844,deviceScaleFactor:1,mobile:true});
    await until("innerWidth===390");
    assert.ok(await evaluate(`['#board svg','#hw-step-range','.hw-step-buttons','#hw-step-types','#hw-steps'].every(s=>{const e=document.querySelector(s),r=e.getBoundingClientRect();return r.left>=0&&r.right<=390&&e.scrollWidth<=e.clientWidth+1})`));
    await send("Emulation.clearDeviceMetricsOverride");
    console.log("PASS main page Shikaku: steps, Japanese/English and 390px layout");
    const largeShikaku = tiledShikaku(100);
    const largeRaw = await evaluate(`(async()=>{
      const sdk=await import('./sdk/v1/index.js'), parts=[];
      const result=await sdk.solve(${JSON.stringify(largeShikaku)},{unlimited:true,onPartial:r=>parts.push(r)});
      return {result,parts};
    })()`);
    contract(largeRaw.result, "shikaku");
    assert.equal(largeRaw.result.solutions, "1");
    assert.equal(largeRaw.result.engine, "kit");
    assert.equal(largeRaw.result.answerKind, "full");
    assert.ok(largeRaw.result.rating != null && largeRaw.result.raw.steps.length > 0);
    assert.equal(largeRaw.parts[0].ratingPending, true);
    assert.deepEqual(largeRaw.parts[0].raw.walls, largeRaw.result.raw.walls);
    const largeSteps = largeRaw.result.raw.steps;
    assert.ok(largeSteps.every(step => step.basic));
    await send("Emulation.setDeviceMetricsOverride", {width:390,height:844,deviceScaleFactor:1,mobile:true});
    await evaluate(`document.querySelector('#url').value=${JSON.stringify(largeShikaku)};document.querySelector('#form').requestSubmit()`);
    await mainBoardReady();
    assert.ok(await evaluate(`(()=>{const b=document.querySelector('#board'),svg=b.firstElementChild;
      return b.scrollWidth>b.clientWidth && b.scrollHeight>b.clientHeight &&
        svg.getBoundingClientRect().width / 100 >= 12 && document.documentElement.scrollWidth<=390 &&
        b.clientHeight<=innerHeight*.7+1 && !document.querySelector('#hw-steps').hidden &&
        !!document.querySelector('#verdict .stars');})()`));
    await evaluate("document.querySelector('#hw-steps summary').click()");
    await until("document.querySelector('.hw-step-board')");
    await evaluate("document.querySelector('#hw-step-group').checked=false;document.querySelector('#hw-step-next').click()");
    const visibleLargeCells = cells => evaluate(`(()=>{const b=document.querySelector('#board'),s=b.firstElementChild;
      const r=b.getBoundingClientRect(),v=s.getBoundingClientRect(),scale=v.width/4006;
      return ${JSON.stringify(cells)}.every(([cell])=>{const x=v.left+(cell%100*40+3)*scale,y=v.top+(Math.floor(cell/100)*40+3)*scale;
        return x>=r.left-1 && y>=r.top-1 && x+40*scale<=r.left+b.clientWidth+1 && y+40*scale<=r.top+b.clientHeight+1});})()`);
    assert.ok(await visibleLargeCells(largeSteps[0].cells));
    assert.ok(await evaluate("[...document.querySelectorAll('#board path.hw-step-current')].some(p=>p.getAttribute('d'))"));
    await evaluate("window.largeStepSvg=document.querySelector('#board svg')");
    const cachedMatchesFresh = at => evaluate(`(async()=>{
      const {boardSVG}=await import('./board.js');
      const cached=document.querySelector('#board svg'), fresh=boardSVG(${JSON.stringify(largeRaw.result.raw)},{step:${at}});
      const paths=svg=>[...svg.querySelectorAll('path')].map(p=>p.getAttribute('d'));
      return cached===window.largeStepSvg && JSON.stringify(paths(cached))===JSON.stringify(paths(fresh));
    })()`);
    const farStep = largeSteps.findIndex(s=>s.cells.length && s.cells.every(([cell])=>cell%100>=85 && cell/100>=85))+1;
    assert.ok(farStep > 0);
    const beforeScroll = await evaluate("scrollY");
    await evaluate(`(()=>{const r=document.querySelector('#hw-step-range');r.value=${farStep};r.dispatchEvent(new Event('input'))})()`);
    assert.ok(await visibleLargeCells(largeSteps[farStep-1].cells));
    assert.equal(await evaluate("scrollY"), beforeScroll);
    assert.ok(await cachedMatchesFresh(farStep));
    await evaluate("document.querySelector('#hw-step-back').click()");
    assert.ok(await visibleLargeCells(largeSteps[farStep-2].cells));
    assert.ok(await cachedMatchesFresh(farStep-1));
    await evaluate("document.querySelector('#hw-step-types button').click()");
    const jumped = await evaluate("Number(document.querySelector('#hw-step-range').value)");
    assert.ok(await visibleLargeCells(largeSteps[jumped-1].cells));
    await evaluate("document.querySelector('#hw-step-first').click()");
    assert.deepEqual(await evaluate("[document.querySelector('#board').scrollLeft,document.querySelector('#board').scrollTop]"), [0,0]);
    assert.ok(await cachedMatchesFresh(0));
    assert.ok(await evaluate(`(async()=>{
      const {boardSVG}=await import('./board.js');
      const raw=cols=>({kind:'shikaku',cols,rows:48,clues:Array(cols*48).fill(-1),numbers:[],walls:[],solutions:'0'});
      const small=boardSVG(raw(48)),large=boardSVG(raw(49));
      return small.getAttribute('width')==='480' && !small.classList.contains('shikaku-large-svg') &&
        large.classList.contains('shikaku-large-svg') && Number(large.getAttribute('width'))>=49*12;
    })()`));
    await evaluate("document.querySelector('#hw-step-group').click();document.querySelector('#hw-step-next').click()");
    assert.equal(await evaluate("Number(document.querySelector('#hw-step-range').value)"), largeSteps.length);
    await evaluate("document.querySelector('[name=language][value=ja]').click()");
    assert.match(await evaluate("document.querySelector('#hw-step-description').textContent"), /マスが決まる/);
    await evaluate("document.querySelector('[name=language][value=en]').click()");
    assert.match(await evaluate("document.querySelector('#hw-step-description').textContent"), /Fixes/);
    assert.equal(await evaluate("document.documentElement.scrollWidth"), 390);
    await send("Emulation.clearDeviceMetricsOverride");
    console.log("PASS large Shikaku: SDK answer, rating and steps, page scrolling, navigation, grouping, bilingual and 390px layout");
    const tooLarge = "p?shikaku/257/256/1";
    const oversized = await evaluate(`(async()=> (await (await import('./sdk/v1/index.js')).solve(${JSON.stringify(tooLarge)})))()`);
    assert.equal(oversized.status, "invalid");
    assert.equal(oversized.errorKey, "error_dimensions");
    assert.equal(oversized.solutions, null);
    assert.equal(oversized.engine, "kit");
    await evaluate(`document.querySelector('#url').value=${JSON.stringify(tooLarge)};document.querySelector('#form').requestSubmit()`);
    await until("!document.querySelector('#solve').disabled && !document.querySelector('#error').hidden");
    assert.match(await evaluate("document.querySelector('#error').textContent"), /Board too large.*65,536/);
    await evaluate("document.querySelector('[name=language][value=ja]').click()");
    assert.match(await evaluate("document.querySelector('#error').textContent"), /盤面が大きすぎます.*65,536/);
    await evaluate("document.querySelector('[name=language][value=en]').click()");
    // Cancelling a large solve stops its worker and makes the form available again.
    await evaluate(`document.querySelector('#url').value=${JSON.stringify(largeShikaku)};document.querySelector('#form').requestSubmit();document.querySelector('#cancel').click()`);
    await until("!document.querySelector('#solve').disabled && document.querySelector('#solving').hidden");
    assert.ok(await evaluate("document.querySelector('#error').hidden"));
    console.log("PASS large Shikaku: oversized SDK error, bilingual page error and cancellation");

    const dbMobile = await evaluate(`(async()=> (await (await import('./sdk/v1/index.js')).solve(${JSON.stringify(sampleFixtures.dbchoco.mobile)})).raw)()`);
    const shapeStep = dbMobile.steps.findIndex(s=>s.shapes.length) + 1;
    assert.ok(shapeStep > 0);
    await evaluate(`document.querySelector('#url').value=${JSON.stringify(sampleFixtures.dbchoco.mobile)};document.querySelector('#form').requestSubmit()`);
    await mainBoardReady();
    assert.ok(await evaluate("!document.querySelector('#hw-steps').hidden"));
    await evaluate("document.querySelector('#hw-steps summary').click()");
    await until("document.querySelector('.hw-step-board')");
    await evaluate(`(()=>{const r=document.querySelector('#hw-step-range');r.value=${shapeStep};r.dispatchEvent(new Event('input'))})()`);
    assert.match(await evaluate("document.querySelector('#detail').textContent"), /dbchoco-kit/);
    assert.match(await evaluate("document.querySelector('#hw-step-description').textContent"), /Remaining shapes/);
    assert.equal(await evaluate("document.querySelectorAll('#hw-step-shapes svg').length"), dbMobile.steps[shapeStep-1].shapes.length);
    assert.equal(await evaluate("document.querySelectorAll('#hw-step-shapes rect').length"), dbMobile.steps[shapeStep-1].shapes.reduce((n,s)=>n+s.cells.length,0));
    await evaluate("document.querySelector('[name=language][value=ja]').click()");
    assert.match(await evaluate("document.querySelector('#hw-step-description').textContent"), /残っていた形/);
    await evaluate("document.querySelector('[name=language][value=en]').click()");
    await send("Emulation.setDeviceMetricsOverride",{width:390,height:844,deviceScaleFactor:1,mobile:true});
    await until("innerWidth===390");
    assert.ok(await evaluate(`['#board svg','#hw-step-range','.hw-step-buttons','#hw-step-types','#hw-steps','#hw-step-shapes'].every(s=>{const e=document.querySelector(s),r=e.getBoundingClientRect();return r.left>=0&&r.right<=390&&e.scrollWidth<=e.clientWidth+1})`));
    await send("Emulation.clearDeviceMetricsOverride");
    await evaluate("document.querySelector('#hw-step-last').click()");
    assert.equal(await evaluate("document.querySelectorAll('#board .hw-step-wall').length"), dbMobile.walls.length);
    assert.equal(await evaluate("document.querySelectorAll('#board .hw-step-open').length"), dbMobile.steps.flatMap(s=>s.open).length);
    console.log("PASS main page Double Choco: steps, shapes, Japanese/English and 390px layout");
    await evaluate(`document.querySelector('#url').value=${JSON.stringify(sampleFixtures.nurimisaki.wide)};document.querySelector('#form').requestSubmit()`);
    await mainBoardReady();
    assert.ok(await evaluate("!document.querySelector('#hw-steps').hidden && !document.querySelector('#hw-steps').open"));
    await evaluate("document.querySelector('#hw-steps summary').click()");
    await until("document.querySelector('.hw-step-board')");
    assert.equal((await nmState()).at,0);
    await send("Emulation.setDeviceMetricsOverride",{width:390,height:844,deviceScaleFactor:1,mobile:true});
    await until("innerWidth===390");
    assert.ok(await evaluate(`(()=>{
      const selectors=['#board svg','#hw-step-range','.hw-step-buttons','#hw-step-types','#hw-steps'];
      return selectors.every(s=>{const el=document.querySelector(s),r=el.getBoundingClientRect();return r.left>=0&&r.right<=390&&el.scrollWidth<=el.clientWidth+1;});
    })()`));
    assert.ok(await evaluate(`(async()=>{
      const {boardSVG}=await import('./board.js');
      const raw={kind:'nurimisaki',cols:20,rows:20,clues:Array(400).fill(-1),black:[],solutions:'2+'};
      const board=document.querySelector('#board'), old=board.firstElementChild, svg=boardSVG(raw);
      board.replaceChildren(svg);
      const rect=svg.getBoundingClientRect(), fits=rect.left>=0&&rect.right<=390&&board.scrollWidth<=board.clientWidth+1;
      board.replaceChildren(old);return fits;
    })()`));
    await send("Emulation.clearDeviceMetricsOverride");
    await evaluate("document.querySelector('[name=language][value=ja]').click();if(!document.querySelector('#hw-step-group').checked)document.querySelector('#hw-step-group').click()");
    console.log("PASS main page Nurimisaki: answer first, rating, navigation, grouping, technique buttons, bilingual steps and 390px/15x10/20x20 layout");
    // Yajilin steps: the problem first, each step shows what it decided, the last step is the whole answer.
    await evaluate(`document.querySelector('#url').value=${JSON.stringify(samples.yajilin)};document.querySelector('#form').requestSubmit()`);
    await mainBoardReady();
    assert.ok(await evaluate("!document.querySelector('#hw-steps').hidden && !document.querySelector('#hw-steps').open"));
    await evaluate("document.querySelector('#hw-steps summary').click()");
    await until("document.querySelector('.hw-step-board')");
    const yjState = () => evaluate(`({
      heading: document.querySelector('#hw-step-heading').textContent,
      description: document.querySelector('#hw-step-description').textContent,
      current: document.querySelectorAll('#board .hw-step-current').length,
      blacks: document.querySelectorAll('#board .hw-step-black').length,
      lines: document.querySelectorAll('#board .hw-step-line').length,
      chips: document.querySelectorAll('#hw-step-types button').length,
      legend: [...document.querySelectorAll('.hw-step-legend li')].filter(li => !li.hidden).length,
    })`);
    const yjTotal = yj.raw.steps.length;
    let yjAt = await yjState();
    assert.equal(yjAt.heading, `0 / ${yjTotal} 手め　問題図`);
    assert.deepEqual([yjAt.current, yjAt.blacks, yjAt.lines], [0, 0, 0]);
    assert.equal(yjAt.chips, new Set(yj.raw.steps.map(step => step.kind)).size);
    assert.equal(yjAt.legend, 2);
    // One at a time: the first step is a basic one and marks what it decided.
    await evaluate("document.querySelector('#hw-step-group').click();document.querySelector('#hw-step-next').click()");
    yjAt = await yjState();
    assert.equal(yjAt.heading, `1 / ${yjTotal} 手め　基本手筋`);
    assert.ok(yjAt.current > 0); assert.ok(yjAt.description.startsWith(yj.raw.steps[0].reasons[0]));
    await evaluate("document.querySelector('#hw-step-last').click()");
    yjAt = await yjState();
    assert.equal(yjAt.blacks, yj.raw.blacks.length); assert.equal(yjAt.lines, yj.raw.hlines.length + yj.raw.vlines.length);
    // In English every step reads without Japanese.
    await evaluate("document.querySelector('[name=language][value=en]').click()");
    for (let at = 1; at <= yjTotal; at++) {
      await evaluate(`(()=>{const r=document.querySelector('#hw-step-range');r.value=${at};r.dispatchEvent(new Event('input',{bubbles:true}))})()`);
      yjAt = await yjState();
      assert.ok(yjAt.heading.startsWith(`Step ${at} / ${yjTotal}`), yjAt.heading);
      assert.doesNotMatch(yjAt.heading + yjAt.description, /[\u3040-\u30ff\u4e00-\u9fff]/);
    }
    await evaluate("document.querySelector('[name=language][value=ja]').click();if(!document.querySelector('#hw-step-group').checked)document.querySelector('#hw-step-group').click()");
    console.log("PASS main page Yajilin steps: problem first, one step at a time, last step is the answer, chips, legend, English");
    // Heyawake: uniqueness and the answer board come first; the rating replaces "measuring" when it arrives.
    const submitHeld = `window.releaseFinal=null;window.holdFinal=true;document.querySelector('#url').value=${JSON.stringify(samples.heyawake)};document.querySelector('#form').requestSubmit()`;
    await evaluate(submitHeld);
    await until("typeof window.releaseFinal==='function' && !document.querySelector('#output').hidden");
    assert.ok(await evaluate("document.querySelector('#hw-steps').hidden"));
    assert.equal(await evaluate("document.querySelector('#verdict .label').textContent"), "唯一解");
    assert.equal(await evaluate("document.querySelector('#verdict .sub').textContent"), "難易度を測定中…");
    assert.equal(await evaluate("document.querySelector('#solve-progress').textContent"), "難易度を測定中…");
    assert.ok(await evaluate("!document.querySelector('#verdict .rating-bar') && !document.querySelector('#verdict .stars') && !document.querySelector('#solving').hidden && document.querySelector('#solve').disabled"));
    assert.match(await evaluate("document.querySelector('#detail').textContent"), /解の個数1/);
    const pendingBoard = await evaluate("boardSnapshot(document.querySelector('#board svg'))");
    assert.deepEqual(pendingBoard, sdkBoards.heyawake);
    await evaluate("document.querySelector('[name=language][value=en]').click()");
    assert.equal(await evaluate("document.querySelector('#verdict .sub').textContent"), "Measuring difficulty…");
    assert.equal(await evaluate("document.querySelector('#solve-progress').textContent"), "Measuring difficulty…");
    await evaluate("document.querySelector('[name=language][value=ja]').click()");
    if (process.env.SDK_CHECK_SCREENSHOTS) {
      const clip=await evaluate("({x:0,y:0,width:document.documentElement.clientWidth,height:Math.ceil(document.querySelector('#detail-box').getBoundingClientRect().bottom+scrollY+20),scale:1})");
      const {data}=await send("Page.captureScreenshot",{format:"png",captureBeyondViewport:true,clip});
      await writeFile(join(process.env.SDK_CHECK_SCREENSHOTS,"heyawake-measuring.png"),Buffer.from(data,"base64"));
    }
    await evaluate("releaseFinal()");
    await mainBoardReady();
    assert.match(await evaluate("document.querySelector('#verdict .label').textContent"), /^★[1-5]\(\d\.\d\d\)$/);
    assert.ok(await evaluate("!!document.querySelector('#verdict .rating-bar') && document.querySelector('#solving').hidden"));
    assert.deepEqual(await evaluate("boardSnapshot(document.querySelector('#board svg'))"), pendingBoard);
    // Stopping while the rating is pending keeps the answer and no longer says "measuring".
    await evaluate(submitHeld);
    await until("typeof window.releaseFinal==='function' && !document.querySelector('#output').hidden");
    await evaluate("document.querySelector('#cancel').click()");
    await until("!document.querySelector('#solve').disabled");
    assert.ok(await evaluate("document.querySelector('#hw-steps').hidden"));
    assert.equal(await evaluate("document.querySelector('#verdict .label').textContent"), "唯一解");
    assert.equal(await evaluate("document.querySelector('#verdict .sub').textContent"), "難易度の測定を中断しました");
    assert.ok(await evaluate("!!document.querySelector('#board svg') && document.querySelector('#solving').hidden && document.querySelector('#error').hidden"));
    await evaluate("window.holdFinal=false");
    console.log("PASS main page Heyawake: unique verdict and answer first, rating after, stop while measuring");
    const stepUrl = "p?heyawake/7/7/c635ipck800u003h7o3232211010";
    const submit = url => evaluate(`document.querySelector('#url').value=${JSON.stringify(url)};document.querySelector('#form').requestSubmit()`);
    const click = selector => evaluate(`document.querySelector(${JSON.stringify(selector)}).click()`);
    const slider = at => evaluate(`{const slider=document.querySelector('#hw-step-range');slider.value=${at};slider.dispatchEvent(new Event('input',{bubbles:true}))}`);
    await evaluate(`(async()=>{window.hwTrace=(await (await import('./sdk/v1/index.js')).solve(${JSON.stringify(stepUrl)})).raw.steps})()`);
    await submit(stepUrl);
    await mainBoardReady();
    const finalBoardHTML = await evaluate("document.querySelector('#board svg').outerHTML");
    const trace = await evaluate("hwTrace");
    const checkStep = async at => {
      const state = await evaluate(`({
        at:document.querySelector('#hw-step-range').valueAsNumber,
        heading:document.querySelector('#hw-step-heading').textContent,
        boards:document.querySelectorAll('#board svg').length,
        decided:document.querySelectorAll('.hw-step-black,.hw-step-white').length,
        current:document.querySelectorAll('.hw-step-current').length,
        recent:document.querySelectorAll('.hw-step-recent').length,
      })`);
      assert.equal(state.at, at);
      assert.ok(state.heading.startsWith(`${at} / ${trace.length} 手め`));
      assert.equal(state.boards, 1);
      assert.equal(state.decided, trace.slice(0, at).reduce((sum, step) => sum + step.cells.length, 0));
      assert.equal(state.current, at ? trace[at - 1].cells.length : 0);
      return state;
    };
    assert.ok(await evaluate("!document.querySelector('#hw-steps').hidden && !document.querySelector('#hw-steps').open"));
    await click("#hw-steps summary");
    await until("document.querySelector('.hw-step-board')");
    await checkStep(0);
    const advanced = trace.findIndex(s => s.level > 1) + 1;
    await click("#hw-step-next");
    assert.equal((await checkStep(advanced)).recent, trace.slice(0, advanced - 1).reduce((sum, step) => sum + step.cells.length, 0));
    await click("#hw-step-back");
    await checkStep(0);
    await click("#hw-step-group");
    await click("#hw-step-next");
    assert.equal((await checkStep(1)).recent, 0);
    await evaluate("document.activeElement.blur()");
    await send("Input.dispatchKeyEvent", { type: "keyDown", key: "ArrowRight" });
    await checkStep(2);
    await send("Input.dispatchKeyEvent", { type: "keyDown", key: "ArrowLeft" });
    await checkStep(1);
    await evaluate("document.querySelector('#url').focus()");
    await send("Input.dispatchKeyEvent", { type: "keyDown", key: "ArrowRight" });
    await checkStep(1);
    await click("#hw-step-last");
    await checkStep(trace.length);
    await click("#hw-step-first");
    await checkStep(0);
    await slider(3);
    await checkStep(3);
    const basics = trace.map((s, i) => s.key === "basic" ? i + 1 : null).filter(Boolean);
    await click("#hw-step-types button:first-child");
    await checkStep(basics[0]);
    await click("#hw-step-types button:first-child");
    await checkStep(basics[1]);
    const ja = await evaluate("document.querySelector('#hw-step-description').textContent");
    await click("[name=language][value=en]");
    assert.match(await evaluate("document.querySelector('#hw-step-heading').textContent"), /^Step \d+ \/ \d+　Lv\.1 Basics$/);
    assert.notEqual(await evaluate("document.querySelector('#hw-step-description').textContent"), ja);
    await click("[name=language][value=ja]");
    await checkStep(basics[1]);
    await click("#hw-steps summary");
    await until("!document.querySelector('.hw-step-board')");
    assert.equal(await evaluate("document.querySelector('#board svg').outerHTML"), finalBoardHTML);
    await click("#hw-steps summary");
    await until("document.querySelector('.hw-step-board')");
    await checkStep(0);
    await submit("p?heyawake/2/1/g10");
    await mainBoardReady();
    assert.ok(await evaluate("!document.querySelector('#hw-steps').hidden && !document.querySelector('#hw-steps').open && !document.querySelector('.hw-step-board')"));
    await submit("p?heyawake/2/1/0g");
    await mainBoardReady();
    assert.ok(await evaluate("document.querySelector('#hw-steps').hidden"));
    console.log("PASS main page Heyawake steps: shared board, navigation, grouping, chips, language, reset and visibility");
    assert.equal(await evaluate("document.querySelector('#supported-puzzles') instanceof HTMLDetailsElement && document.querySelector('#supported-kinds').children.length===141"), true);
    for (const [url, heading] of [
      [cspuzFixtures.unique.hitori, null],
      [cspuzFixtures.multiple.enumerable, "解の一例"],
      [cspuzFixtures.multiple.common, "確定しているマスのみ"],
    ]) {
      await evaluate(`document.querySelector('#url').value=${JSON.stringify(url)};document.querySelector('#form').requestSubmit()`);
      await mainBoardReady();
      assert.equal(await evaluate("!!document.querySelector('#board svg')"),true);
      assert.equal(await evaluate("document.querySelector('#board-heading').hidden"),heading===null);
      if(heading)assert.equal(await evaluate("document.querySelector('#board-heading').textContent"),heading);
      if(process.env.SDK_CHECK_SCREENSHOTS) {
        const clip=await evaluate("({x:0,y:0,width:document.documentElement.clientWidth,height:Math.ceil(document.querySelector('#detail-box').getBoundingClientRect().bottom+scrollY+20),scale:1})");
        const {data}=await send("Page.captureScreenshot",{format:"png",captureBeyondViewport:true,clip});
        await writeFile(join(process.env.SDK_CHECK_SCREENSHOTS, heading ? heading.includes("確定") ? "cspuz-common.png" : "cspuz-example.png" : "cspuz-unique.png"),Buffer.from(data,"base64"));
      }
      assert.equal(await evaluate("document.querySelector('#verdict .rating-bar')"),null);
      assert.match(await evaluate("document.querySelector('#detail').textContent"),/cspuz_core（MIT）/);
    }
    await evaluate("document.querySelector('[name=language][value=en]').click()");
    assert.equal(await evaluate("document.querySelector('#board-heading').textContent"),"Cells determined in all solutions");
    assert.match(await evaluate("document.querySelector('#detail').textContent"),/Hitori/);
    await evaluate("document.querySelector('[name=language][value=ja]').click()");
    console.log("PASS main page cspuz SVG, verdict, details, bilingual headings and supported-puzzle disclosure");
    await evaluate("document.querySelector('#url').value='broken URL';document.querySelector('#form').requestSubmit()");
    await until("!document.querySelector('#solve').disabled && !document.querySelector('#error').hidden");
    assert.match(await evaluate("document.querySelector('#error').textContent"), /^対応していないパズルです/);
    console.log("PASS host form and existing solver DOM result, query parameters and same-origin worker");
    assert.deepEqual(exceptions, []);
    console.log(JSON.stringify({ browser: version.Browser, node: process.version, status: "PASS" }));
  }
} catch (error) {
  console.error(error);
  process.exitCode = 1;
} finally {
  ws?.close();
  for (const p of pending.values()) clearTimeout(p.timer);
  for (const child of children.reverse()) {
    if (!child.pid || child.exitCode !== null || child.signalCode) continue;
    const exited = new Promise(resolve => child.once("exit", resolve));
    child.kill("SIGTERM");
    await Promise.race([exited, delay(5000)]);
    if (child.exitCode === null && !child.signalCode) { child.kill("SIGKILL"); await exited; }
  }
  if (profile) await rm(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
}
