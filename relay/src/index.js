// The relay of iSender. It keeps closed envelopes until they are picked up and passes them on at once to whoever is
// there. It can't read messages, doesn't know who sends them, and writes down no addresses.
import { DurableObject } from "cloudflare:workers";
import { schnorr } from "@noble/curves/secp256k1";
import { sha256 } from "@noble/hashes/sha2";
import { bytesToHex } from "@noble/hashes/utils";

// kind: how many days it is kept. Whatever isn't here isn't taken.
const DAYS = 86400;
const KEEP = { 0: 0, 7: 180, 42: 365, 1059: 60, 1515: 180, 20078: 0, 10050: 0, 30078: 0 };
const MOST_BYTES = 140_000;
const MOST_ROWS = 400;

const now = () => Math.floor(Date.now() / 1000);
const once = (k) => k === 0 || (k >= 10000 && k < 20000);
const named = (k) => k >= 30000 && k < 40000;
const hex64 = (s) => typeof s === "string" && /^[0-9a-f]{64}$/.test(s);

/** Whether an event is well formed, not ahead of time, and really signed. */
export function sound(e) {
  if (!e || !hex64(e.id) || !hex64(e.pubkey) || typeof e.sig !== "string" || !/^[0-9a-f]{128}$/.test(e.sig)) return "invalid: malformed";
  if (!(e.kind in KEEP)) return "blocked: only what iSender needs is kept here";
  if (!Number.isInteger(e.created_at) || e.created_at > now() + 900) return "invalid: from the future";
  if (typeof e.content !== "string" || !Array.isArray(e.tags) || e.tags.length > 200 || !e.tags.every((t) => Array.isArray(t) && t.every((x) => typeof x === "string"))) return "invalid: malformed";
  const text = JSON.stringify([0, e.pubkey, e.created_at, e.kind, e.tags, e.content]);
  if (bytesToHex(sha256(new TextEncoder().encode(text))) !== e.id) return "invalid: wrong id";
  try {
    return schnorr.verify(e.sig, e.id, e.pubkey) ? null : "invalid: bad signature";
  } catch {
    return "invalid: bad signature";
  }
}
/** Whether an event is among what somebody listens for. */
export function fits(e, f) {
  if (f.ids && !f.ids.includes(e.id)) return false;
  if (f.kinds && !f.kinds.includes(e.kind)) return false;
  if (f.authors && !f.authors.includes(e.pubkey)) return false;
  if (f.since && e.created_at < f.since) return false;
  if (f.until && e.created_at > f.until) return false;
  for (const k of Object.keys(f)) if (k[0] === "#" && !e.tags.some((t) => t[0] === k[1] && f[k].includes(t[1]))) return false;
  return true;
}
/** Only what makes sense as a question, and not too much of it. */
function clean(f) {
  if (!f || typeof f !== "object" || Array.isArray(f)) return null;
  const o = {};
  for (const [k, v] of Object.entries(f)) {
    if (["ids", "authors"].includes(k) || /^#[a-zA-Z]$/.test(k)) {
      if (!Array.isArray(v) || !v.every((x) => typeof x === "string" && x.length < 200)) return null;
      o[k] = v.slice(0, 60);
    } else if (k === "kinds") {
      if (!Array.isArray(v) || !v.every(Number.isInteger)) return null;
      o[k] = v.slice(0, 20);
    } else if (["since", "until", "limit"].includes(k) && Number.isInteger(v)) o[k] = v;
  }
  // envelopes are only given to somebody who says whose they want
  const open = !o.kinds || o.kinds.includes(1059);
  if (open && !o["#p"] && !o.ids) return null;
  return o;
}

export class Relay extends DurableObject {
  constructor(ctx, env) {
    super(ctx, env);
    this.sql = ctx.storage.sql;
    this.sql.exec(`CREATE TABLE IF NOT EXISTS e (id TEXT PRIMARY KEY, pk TEXT, kind INTEGER, at INTEGER, d TEXT, gone INTEGER, body TEXT) WITHOUT ROWID;
      CREATE INDEX IF NOT EXISTS e_pk ON e (pk, kind, at); CREATE INDEX IF NOT EXISTS e_gone ON e (gone) WHERE gone > 0;
      CREATE TABLE IF NOT EXISTS t (k TEXT, v TEXT, at INTEGER, id TEXT, PRIMARY KEY (k, v, at, id)) WITHOUT ROWID;`);
    ctx.setWebSocketAutoResponse(new WebSocketRequestResponsePair("ping", "pong"));
  }
  async fetch() {
    if (this.ctx.getWebSockets().length > 5000) return new Response("Full, try again later", { status: 503 });
    const [a, b] = Object.values(new WebSocketPair());
    this.ctx.acceptWebSocket(b);
    b.serializeAttachment({ s: {}, n: 0, t: now() });
    if (!(await this.ctx.storage.getAlarm())) await this.ctx.storage.setAlarm(Date.now() + DAYS * 1000);
    return new Response(null, { status: 101, webSocket: a });
  }
  webSocketMessage(ws, m) {
    const say = (x) => { try { ws.send(JSON.stringify(x)); } catch {} };
    if (typeof m !== "string" || m.length > MOST_BYTES) return say(["NOTICE", "too large"]);
    const me = ws.deserializeAttachment();
    // twenty things a second are plenty
    if (now() - me.t > 10) [me.n, me.t] = [0, now()];
    if (++me.n > 200) { ws.serializeAttachment(me); return say(["NOTICE", "rate-limited: slow down"]); }
    let a;
    try { a = JSON.parse(m); } catch { return say(["NOTICE", "not JSON"]); }
    if (!Array.isArray(a)) return;
    if (a[0] === "EVENT") {
      const e = a[1];
      const bad = sound(e);
      if (bad) say(["OK", String(e?.id ?? ""), false, bad]);
      else {
        const fresh = this.keep(e);
        say(["OK", e.id, true, fresh ? "" : "duplicate:"]);
        if (fresh) this.pass(e);
      }
    } else if (a[0] === "REQ" && typeof a[1] === "string" && a[1].length <= 64) {
      const f = a.slice(2, 8).map(clean);
      if (!f.length || f.includes(null)) { say(["CLOSED", a[1], "blocked: ask for something narrower"]); }
      else {
        me.s[a[1]] = f;
        if (Object.keys(me.s).length > 24) delete me.s[Object.keys(me.s)[0]];
        // what doesn't fit into the notes about this line isn't listened for, only looked up
        try { ws.serializeAttachment(me); } catch { delete me.s[a[1]]; }
        const seen = new Set();
        for (const x of f) for (const b of this.find(x)) { const id = b.slice(7, 71); if (!seen.has(id)) { seen.add(id); try { ws.send(`["EVENT",${JSON.stringify(a[1])},${b}]`); } catch {} } }
        say(["EOSE", a[1]]);
      }
    } else if (a[0] === "CLOSE") delete me.s[a[1]];
    ws.serializeAttachment(me);
  }
  webSocketClose(ws) { try { ws.close(); } catch {} }
  webSocketError() {}
  /** Stores an event. False when it was there already, or something newer is. */
  keep(e) {
    // heard by those who are there, and never written down
    if (e.kind >= 20000 && e.kind < 30000) return true;
    if (this.sql.exec("SELECT 1 FROM e WHERE id = ?", e.id).toArray().length) return false;
    const d = named(e.kind) ? (e.tags.find((t) => t[0] === "d")?.[1] ?? "").slice(0, 100) : "";
    if (once(e.kind) || named(e.kind)) {
      const old = this.sql.exec("SELECT id, at FROM e WHERE pk = ? AND kind = ? AND d = ?", e.pubkey, e.kind, d).toArray();
      if (old.some((o) => o.at > e.created_at)) return false;
      old.forEach((o) => this.drop(o.id));
    }
    const until = Number(e.tags.find((t) => t[0] === "expiration")?.[1]) || 0;
    if (until && until < now()) return false;
    const days = KEEP[e.kind];
    const gone = Math.min(until || Infinity, days ? now() + days * DAYS : Infinity);
    const body = JSON.stringify({ id: e.id, pubkey: e.pubkey, created_at: e.created_at, kind: e.kind, tags: e.tags, content: e.content, sig: e.sig });
    this.sql.exec("INSERT INTO e VALUES (?, ?, ?, ?, ?, ?, ?)", e.id, e.pubkey, e.kind, e.created_at, d, gone === Infinity ? 0 : gone, body);
    const seen = new Set();
    for (const t of e.tags) {
      if (t[0]?.length !== 1 || !t[1] || t[1].length > 200 || seen.has(t[0] + t[1]) || seen.size > 24) continue;
      seen.add(t[0] + t[1]);
      this.sql.exec("INSERT OR IGNORE INTO t VALUES (?, ?, ?, ?)", t[0], t[1], e.created_at, e.id);
    }
    return true;
  }
  drop(id) {
    const r = this.sql.exec("SELECT at, body FROM e WHERE id = ?", id).toArray()[0];
    if (!r) return;
    for (const t of JSON.parse(r.body).tags) if (t[0]?.length === 1 && t[1]) this.sql.exec("DELETE FROM t WHERE k = ? AND v = ? AND at = ? AND id = ?", t[0], t[1].slice(0, 200), r.at, id);
    this.sql.exec("DELETE FROM e WHERE id = ?", id);
  }
  /** Looks up what was asked for, newest first, always along an index. */
  find(f) {
    const n = Math.max(1, Math.min(f.limit ?? MOST_ROWS, MOST_ROWS));
    const q = (l) => l.map(() => "?").join(",");
    const tag = Object.keys(f).find((k) => k[0] === "#");
    const w = [], v = [];
    let from = "e";
    if (f.ids) { w.push(`e.id IN (${q(f.ids)})`); v.push(...f.ids); }
    else if (tag) {
      from = "t JOIN e ON e.id = t.id";
      w.push("t.k = ?", `t.v IN (${q(f[tag])})`);
      v.push(tag[1], ...f[tag]);
      if (f.since) { w.push("t.at >= ?"); v.push(f.since); }
    }
    if (f.authors) { w.push(`e.pk IN (${q(f.authors)})`); v.push(...f.authors); }
    if (!w.length) return [];
    if (f.kinds) { w.push(`e.kind IN (${q(f.kinds)})`); v.push(...f.kinds); }
    if (f.since) { w.push("e.at >= ?"); v.push(f.since); }
    if (f.until) { w.push("e.at <= ?"); v.push(f.until); }
    w.push("(e.gone = 0 OR e.gone > ?)"); v.push(now());
    const rows = this.sql.exec(`SELECT DISTINCT e.body AS body, e.at FROM ${from} WHERE ${w.join(" AND ")} ORDER BY e.at DESC LIMIT ${n}`, ...v).toArray();
    return rows.map((r) => r.body).filter((b) => fits(JSON.parse(b), f));
  }
  pass(e) {
    const b = JSON.stringify(e);
    for (const ws of this.ctx.getWebSockets()) {
      const s = ws.deserializeAttachment()?.s ?? {};
      for (const [n, f] of Object.entries(s)) if (f.some((x) => fits(e, x))) { try { ws.send(`["EVENT",${JSON.stringify(n)},${b}]`); } catch {} }
    }
  }
  /** Once a day: whatever is past its time goes. */
  async alarm() {
    for (const r of this.sql.exec("SELECT id FROM e WHERE gone > 0 AND gone < ? LIMIT 20000", now()).toArray()) this.drop(r.id);
    await this.ctx.storage.setAlarm(Date.now() + DAYS * 1000);
  }
}
export default {
  async fetch(req, env) {
    if (req.headers.get("Upgrade")?.toLowerCase() === "websocket") return env.RELAY.get(env.RELAY.idFromName("one")).fetch(req);
    if (req.headers.get("Accept")?.includes("application/nostr+json")) {
      return Response.json({ name: "iSender relay", description: "Passes on the closed envelopes of iSender, the messenger of Simple Shell.", supported_nips: [1, 11, 17, 40, 59], software: "https://github.com/gdnarrator-sketch/simple-shell/tree/main/relay", version: "1.0.0", limitation: { max_message_length: MOST_BYTES, max_limit: MOST_ROWS } }, { headers: { "Access-Control-Allow-Origin": "*", "Content-Type": "application/nostr+json" } });
    }
    return new Response("This is the relay of iSender, the messenger of Simple Shell. It passes on closed envelopes and can't read what is in them.\n", { headers: { "Content-Type": "text/plain; charset=utf-8" } });
  },
};
