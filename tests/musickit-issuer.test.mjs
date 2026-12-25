import { test } from "node:test";
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { generateKeyPairSync, verify } from "node:crypto";
import { mkdtempSync, writeFileSync, unlinkSync, rmdirSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { createServer } from "node:net";

test("issuer signs locally using a disposable key", {timeout:15000}, async t => {
  const probe=createServer();
  probe.listen(0,"127.0.0.1");
  await once(probe,"listening");
  const port=probe.address().port;
  await new Promise(resolve=>probe.close(resolve));
  const dir=mkdtempSync(join(tmpdir(),"nk-test-"));
  const path=join(dir,"sample.pem");
  const {privateKey,publicKey}=generateKeyPairSync("ec",{namedCurve:"prime256v1"});
  writeFileSync(path,privateKey.export({format:"pem",type:"pkcs8"}),{mode:0o600});
  const server=spawn(process.execPath,[fileURLToPath(new URL("../scripts/musickit-issuer.mjs",import.meta.url))],{
    windowsHide:true,env:{PORT:String(port),APPLE_KEY_ID:"TEST000001",APPLE_TEAM_ID:"TEAM000001",APPLE_PRIVATE_KEY_PATH:path}});
  t.after(()=>{server.kill();unlinkSync(path);rmdirSync(dir);});
  await once(server.stdout,"data");
  const endpoint="http://127.0.0.1:"+port+"/apple-token";
  const reply=await fetch(endpoint);
  assert.equal(reply.status,200);
  assert.equal(reply.headers.get("cache-control"),"no-store");
  const {token}=await reply.json();
  const [head,body,sig]=token.split(".");
  const claims=JSON.parse(Buffer.from(body,"base64url"));
  assert.equal(claims.exp-claims.iat,3600);
  assert.equal(claims.iss,"TEAM000001");
  assert.equal(verify("sha256",Buffer.from(head+"."+body),{key:publicKey,dsaEncoding:"ieee-p1363"},Buffer.from(sig,"base64url")),true);
  assert.equal((await fetch(endpoint,{method:"POST"})).status,405);
  assert.equal((await fetch(endpoint+"/other")).status,404);
});
