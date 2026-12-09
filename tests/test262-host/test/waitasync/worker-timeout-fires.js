/*---
description: a worker's waitAsync with a short timeout times out
flags: [async, noStrict]
---*/
var src = 'var s=new Int32Array(new SharedArrayBuffer(4)); Atomics.waitAsync(s,0,0,50).value.then(function(v){postMessage(v);});';
var w = new Worker(URL.createObjectURL(new Blob([src], {type:'text/javascript'})));
w.onmessage = function (e) { assert.sameValue(e.data, 'timed-out'); w.terminate(); $DONE(); };
