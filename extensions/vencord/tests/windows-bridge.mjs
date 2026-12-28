import assert from 'node:assert/strict';
import {fetchMatch,fetchNow} from '../nkshawaLyrics/native.ts';
import {parseLyricResponse, extractFriendMatchMeta} from '../nkshawaLyrics/protocol.ts';
const delay=ms=>new Promise(resolve=>setTimeout(resolve,ms));
let res;
for(let i=0;i<50;i++){res=await fetchNow(null);if(res.ok)break;await delay(110)}
assert.equal(res.ok,true);
assert.equal(parseLyricResponse(res.body).line,'Local 1');
const activity={name:'NkShawa',details:'Fixture',state:'Aurora · ♫',timestamps:{start:Date.now()-2450}};
const meta=extractFriendMatchMeta([activity]);
assert.equal(meta.artist,'Aurora');
const read=async(t,ms)=>parseLyricResponse((await fetchMatch(null,t,meta.artist,ms)).body);
assert.equal((await read(meta.title,meta.elapsedMs)).line,'Local 2');
assert.equal((await read(meta.title,50)).line,'Local 1');
assert.equal((await read('Missing',50)).active,false);
assert.equal((await read(meta.title,61000)).active,false);
assert.equal(extractFriendMatchMeta([{...activity,state:'Aurora'}]),null);
console.log('PASS native helper + actual Windows bridge: heartbeat, local cue, remote metadata, elapsed, seek, missing, expired, no marker');

