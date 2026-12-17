// plop 을 Node(18+)·Deno·브라우저 밖 자바스크립트에서 부르는 작은 꾸러미 (b3c-1211, 대조 152·153). 의존성 없음.
//
//   import { Plop } from "./plop.mjs";
//   const p = new Plop();                       // 주소: PLOP_URL > HUB_URL > http://127.0.0.1:8787 · 키: PLOP_KEY > HUB_KEY
//   const jid = await p.submit("안내문 초안 써 줘");
//   const job = await p.wait(jid, { timeout: 900 });
//   console.log((await p.result(jid)).text);
//   for await (const line of p.follow(jid)) console.log(line);

const env = (typeof process !== "undefined" && process.env) || {};
export const END = ["done", "failed", "canceled"];

export class PlopError extends Error {
  constructor(msg, status = null, data = {}) {
    super(msg);
    this.status = status;
    this.data = data;
  }
}

export class Plop {
  constructor({ url, key, timeout = 30 } = {}) {
    this.url = (url || env.PLOP_URL || env.HUB_URL || "http://127.0.0.1:8787").replace(/\/+$/, "");
    this.key = key || env.PLOP_KEY || env.HUB_KEY || "";
    this.timeout = timeout;
    this.last = null;
  }

  async call(method, path, body, timeout) {
    const headers = { Accept: "application/json" };
    if (method !== "GET") headers["Content-Type"] = "application/json";
    if (this.key) headers["X-Hub-Key"] = this.key;
    let r;
    try {
      r = await fetch(this.url + path, {
        method,
        headers,
        body: method === "GET" ? undefined : JSON.stringify(body || {}),
        signal: AbortSignal.timeout((timeout || this.timeout) * 1000),
      });
    } catch (e) {
      throw new PlopError(`plop 에 닿지 않아요(${this.url}): ${e.message}`);
    }
    const raw = await r.text();
    let d;
    try {
      d = JSON.parse(raw || "{}");
    } catch {
      d = { error: raw.slice(0, 200) };
    }
    if (r.status !== 200) throw new PlopError(d.error || `plop 이 ${r.status} 로 답했어요.`, r.status, d);
    return d;
  }

  async submit(text, { thread, engine } = {}) {
    const body = { text: String(text), mode: "task", from: "hub" };
    if (thread) body.thread = Number(thread);
    if (engine) body.engine = engine;
    const out = await this.call("POST", "/capture", body);
    const ids = (out.parts || []).filter((x) => x && Number.isInteger(x.id)).map((x) => x.id);
    if (out.quick && Number.isInteger(out.quick.job)) ids.push(out.quick.job);
    out.jobs = ids;
    this.last = out;
    return ids.length ? ids[0] : null;
  }

  async job(jid, wait = 0) {
    return (await this.call("GET", `/jobs/${Number(jid)}${wait ? `?wait=${wait}` : ""}`, null, wait + 30)).job;
  }

  async wait(jid, { timeout, step = 110 } = {}) {
    const end = timeout ? Date.now() + timeout * 1000 : null;
    for (;;) {
      const left = end === null ? step : Math.max(1, Math.min(step, Math.floor((end - Date.now()) / 1000)));
      const j = await this.job(jid, left);
      if (END.includes(j.status) || j.need) return j;
      if (end !== null && Date.now() >= end) throw new Error(`${jid}번이 아직 ${j.status} 이에요.`);
    }
  }

  async result(jid) {
    const j = await this.job(jid);
    return { id: j.id, status: j.status, title: j.title || "", summary: j.summary || "", text: j.result_text || "", path: j.path || "", error: j.error || "" };
  }

  async *follow(jid, { filter = "", wait = 25 } = {}) {
    let start = 0;
    for (;;) {
      const q = new URLSearchParams({ from: String(start), wait: String(wait), filter });
      const d = await this.call("GET", `/jobs/${Number(jid)}/log?${q}`, null, wait + 30);
      for (const line of d.lines || []) yield line;
      start = d.next ?? start;
      if (!(d.lines || []).length && !d.alive) {
        const st = (await this.job(jid)).status;
        if (END.includes(st) || d.exists === false) return;
      }
    }
  }
}
