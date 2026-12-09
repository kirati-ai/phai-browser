/*---
description: a wait woken before its long timeout resolves "ok" and leaves nothing behind
flags: [async]
---*/
var s = new Int32Array(new SharedArrayBuffer(4));
var p = Atomics.waitAsync(s, 0, 0, 100000).value;
assert.sameValue(Atomics.notify(s, 0), 1);
p.then(function (v) { assert.sameValue(v, 'ok'); }).then($DONE, $DONE);
