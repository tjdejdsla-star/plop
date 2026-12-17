// 예 3: Node 에서 맡기고 기다려 결과 받기.  node clients/examples/ask.mjs "오늘 할 일 세 줄로 정리해 줘"
import { Plop } from "../plop.mjs";

const p = new Plop();
const jid = await p.submit(process.argv.slice(2).join(" ") || "plop 이 잘 켜져 있는지 한 줄로 답해 줘");
if (jid === null) {
  console.log("대화로 받았어요(일 번호 없음).");
  process.exit(0);
}
await p.wait(jid, { timeout: 900 });
const r = await p.result(jid);
console.log(`${jid}번 ${r.status} · ${r.title}`);
console.log(r.text || r.summary || r.error);
process.exit(r.status === "done" ? 0 : 1);
